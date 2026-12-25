//! The update notice (`cook/design/sohrus-extras.md` item 3). A check 30 s after start, and once a day from then on, asks
//! GitHub for the latest release's `roqa-update.txt`: a small manifest whose ECDSA P-256 signature is checked with
//! Windows CNG against the public key built into ROQA. Only a strictly newer stable version is offered. Update downloads
//! the file next to `roqa.exe` on a short-lived worker, hashing it as it arrives; Restart swaps the verified file in and
//! starts it. Nothing runs while the switch is off, and a failed download is not retried unless asked.

use crate::{
    chan::{Receiver, Sender, channel},
    weather_os::{get, request_until},
};
use std::os::windows::{ffi::OsStrExt, io::AsRawHandle};
use std::{
    fs::File,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8, Ordering},
    },
    time::{Duration, Instant},
};
use windows::Win32::Security::Cryptography::*;
use windows::Win32::{Foundation::HANDLE, Storage::FileSystem::*};

/// The owner's repository; the manifest is its latest release's asset.
pub const REPO: &str = "AhmedGamalFarouk/ROQA";
/// How the new ROQA is told it was opened by an update: this word, then the id of the process it waits for.
pub const UPDATED: &str = "--updated";

/// The page with each version's notes, the newest first.
pub fn notes() -> String {
    format!("https://github.com/{REPO}/releases")
}
/// Release signing public point (P-256, X then Y). The private key stays outside the repository.
const PUBLIC_KEY: [u8; 64] = [
    0x51, 0x17, 0x7d, 0x27, 0xcf, 0xce, 0x9b, 0xff, 0x6b, 0x31, 0xed, 0x1b, 0x21, 0xb9, 0x37, 0x82,
    0xba, 0xc6, 0x09, 0x1b, 0xb1, 0x87, 0x17, 0xe0, 0xa0, 0x4b, 0x48, 0xdc, 0x24, 0x3c, 0x26, 0xf7,
    0xfd, 0xf0, 0xba, 0x0a, 0x46, 0x3f, 0x9f, 0x5e, 0x23, 0xf0, 0xcb, 0xf4, 0x1f, 0xd2, 0xbf, 0xb1,
    0x9b, 0xdd, 0x5c, 0xbf, 0x8e, 0x7f, 0x27, 0x1c, 0xfb, 0x6f, 0x76, 0x5b, 0x54, 0x2e, 0xb4, 0x52,
];
/// The check waits this long after start.
pub const CHECK_AFTER: Duration = Duration::from_secs(30);
/// And again this long after a check that offered nothing: many PCs only sleep, so ROQA seldom starts.
const CHECK_AGAIN: Duration = Duration::from_secs(24 * 3600);
const MANIFEST_MAX: usize = 4096;
const SIZE_MAX: u64 = 16 << 20;
/// Room for 10 MB at 0.3 Mbit/s.
const DOWNLOAD_TIME: Duration = Duration::from_secs(300);
/// Release assets are served from these hosts after GitHub's redirect.
const ASSET_HOSTS: [&str; 2] = [
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];
const WAKE: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 57;

/// A verified manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    pub version: String,
    size: u64,
    sha256: [u8; 32],
    url: String,
}

fn version(text: &str) -> Option<[u32; 3]> {
    let mut parts = text.split('.');
    let mut out = [0; 3];
    for slot in &mut out {
        let part = parts.next()?;
        if part.is_empty()
            || !part.bytes().all(|b| b.is_ascii_digit())
            || part.len() > 9
            || (part.len() > 1 && part.starts_with('0'))
        {
            return None;
        }
        *slot = part.parse().ok()?;
    }
    parts.next().is_none().then_some(out)
}

/// `candidate` is a strictly newer stable `x.y.z` than `current`.
pub fn newer(candidate: &str, current: &str) -> bool {
    version(candidate)
        .zip(version(current))
        .is_some_and(|(a, b)| a > b)
}

fn hex32(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (at, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(2 * at..2 * at + 2)?, 16).ok()?;
    }
    Some(out)
}

fn base64(text: &str) -> Option<Vec<u8>> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    let text = text.trim_end_matches('=');
    let (mut out, mut bits, mut acc) = (Vec::new(), 0u32, 0u32);
    for c in text.bytes() {
        acc = acc << 6 | u32::from(value(c)?);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// `https://host/path` split, or none for anything else.
fn https(url: &str) -> Option<(&str, &str)> {
    if url.bytes().any(|c| c <= b' ' || c == b'\\' || c == b'#') {
        return None;
    }
    let rest = url.strip_prefix("https://")?;
    let at = rest.find('/')?;
    let host = &rest[..at];
    (!host.is_empty() && !host.contains(['@', ':'])).then(|| (host, &rest[at..]))
}

/// A redirect may only lead to GitHub's release-asset hosts.
fn asset_redirect(url: &str) -> Option<(&str, &str)> {
    https(url).filter(|(host, _)| ASSET_HOSTS.contains(host))
}

/// The manifest's lines in order, then the signature over the exact bytes before the `sig` line; none when
/// anything is missing, extra, malformed or too big.
fn parse(text: &str) -> Option<(Manifest, &str, Vec<u8>)> {
    if text.len() > MANIFEST_MAX {
        return None;
    }
    let sig_at = text.find("\nsig ")? + 1;
    let (signed, sig_line) = text.split_at(sig_at);
    let signature = sig_line.strip_prefix("sig ")?;
    let signature = signature.strip_suffix('\n').unwrap_or(signature);
    if signature.len() != 88 || !signature.ends_with("==") {
        return None;
    }
    let sig = base64(signature)?;
    if sig.len() != 64 {
        return None;
    }
    let mut lines = signed.lines();
    let mut field = |name: &str| lines.next()?.strip_prefix(name)?.strip_prefix(' ');
    (field("roqa-update")? == "1").then_some(())?;
    let version_text = field("version")?;
    version(version_text)?;
    let size_text = field("size")?;
    if !size_text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let size: u64 = size_text.parse().ok()?;
    let sha256 = hex32(field("sha256")?)?;
    let url = field("url")?;
    if lines.next().is_some() || !(1..=SIZE_MAX).contains(&size) || https(url)?.0 != "github.com" {
        return None;
    }
    Some((
        Manifest {
            version: version_text.to_owned(),
            size,
            sha256,
            url: url.to_owned(),
        },
        signed,
        sig,
    ))
}

/// SHA-256 with Windows CNG, fed as bytes arrive.
struct Sha(BCRYPT_HASH_HANDLE);
impl Sha {
    fn new() -> Option<Self> {
        let mut handle = BCRYPT_HASH_HANDLE::default();
        // SAFETY: the SHA-256 pseudo-handle needs no provider; the out handle is a live local.
        unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut handle, None, None, 0) }
            .is_ok()
            .then_some(Self(handle))
    }
    fn add(&mut self, data: &[u8]) -> bool {
        // SAFETY: a live hash object and a live slice.
        unsafe { BCryptHashData(self.0, data, 0) }.is_ok()
    }
    fn finish(self) -> Option<[u8; 32]> {
        let mut out = [0u8; 32];
        // SAFETY: a live hash object and a 32-byte output, SHA-256's length.
        unsafe { BCryptFinishHash(self.0, &mut out, 0) }
            .is_ok()
            .then_some(out)
    }
}
impl Drop for Sha {
    fn drop(&mut self) {
        // SAFETY: the hash object this struct created, destroyed once.
        let _ = unsafe { BCryptDestroyHash(self.0) };
    }
}

/// ECDSA P-256 over SHA-256 of `message`: `signature` is r then s (64 bytes), `key` the public point.
fn verify(key: &[u8; 64], message: &[u8], signature: &[u8]) -> bool {
    let Some(digest) = Sha::new().and_then(|mut sha| sha.add(message).then_some(sha)?.finish())
    else {
        return false;
    };
    if signature.len() != 64 {
        return false;
    }
    let mut blob = Vec::with_capacity(72);
    blob.extend_from_slice(&BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes());
    blob.extend_from_slice(&32u32.to_le_bytes());
    blob.extend_from_slice(key);
    // SAFETY: the pseudo-handle needs no provider; the key handle is destroyed below; slices are live locals.
    unsafe {
        let mut handle = BCRYPT_KEY_HANDLE::default();
        if BCryptImportKeyPair(
            BCRYPT_ECDSA_P256_ALG_HANDLE,
            None,
            BCRYPT_ECCPUBLIC_BLOB,
            &mut handle,
            &blob,
            0,
        )
        .is_err()
        {
            return false;
        }
        let good = BCryptVerifySignature(handle, None, &digest, signature, BCRYPT_FLAGS(0)).is_ok();
        let _ = BCryptDestroyKey(handle);
        good
    }
}

/// The signed manifest, verified against `key`; `Ok(None)` when it is not newer than `current`.
fn accept(text: &str, key: &[u8; 64], current: &str) -> Result<Option<Manifest>, ()> {
    let (manifest, signed, sig) = parse(text).ok_or(())?;
    if !verify(key, signed.as_bytes(), &sig) {
        return Err(());
    }
    Ok(newer(&manifest.version, current).then_some(manifest))
}

/// The downloaded file next to `roqa.exe`, its write handle held so nothing can replace the verified bytes. It is
/// deleted when dropped, unless it was swapped in.
pub struct Part {
    path: PathBuf,
    file: Option<File>,
}
impl Part {
    /// A new, exclusively created file; only this held handle can rename or delete it.
    #[expect(
        clippy::disallowed_methods,
        reason = "the explicitly requested update asset is created exclusively beside ROQA, not saved user content"
    )]
    fn create(folder: &Path) -> std::io::Result<Self> {
        use std::os::windows::fs::OpenOptionsExt;
        let mut random = [0u8; 16];
        // SAFETY: the OS fills this live buffer; no persistent random provider is needed.
        unsafe { BCryptGenRandom(None, &mut random, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }
            .ok()
            .map_err(std::io::Error::other)?;
        let path = folder.join(format!("roqa.{:032x}.part", u128::from_le_bytes(random)));
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .access_mode(0x40000000 | 0x10000) // GENERIC_WRITE | DELETE for handle-based rename/delete
            .share_mode(FILE_SHARE_READ.0)
            .custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0)
            .open(&path)?;
        Ok(Self {
            path,
            file: Some(file),
        })
    }

    /// Renames the held file, never a path another process could substitute.
    fn rename(&mut self, path: &Path) -> std::io::Result<()> {
        self.keep()?;
        let file = self
            .file
            .as_ref()
            .ok_or_else(|| std::io::Error::other("Closed update"))?;
        let path = std::path::absolute(path)?;
        let name: Vec<u16> = path.as_os_str().encode_wide().collect();
        let offset = std::mem::offset_of!(FILE_RENAME_INFO, FileName);
        let size = offset + name.len() * 2;
        // u64 storage preserves FILE_RENAME_INFO's alignment and its variable trailing name.
        let mut storage = vec![0u64; size.div_ceil(8)];
        // SAFETY: aligned, zeroed storage covers the header and the complete UTF-16 name; the file is held.
        unsafe {
            let info = storage.as_mut_ptr().cast::<FILE_RENAME_INFO>();
            (*info).FileNameLength = (name.len() * 2) as u32;
            std::ptr::copy_nonoverlapping(name.as_ptr(), (*info).FileName.as_mut_ptr(), name.len());
            SetFileInformationByHandle(
                HANDLE(file.as_raw_handle()),
                FileRenameInfo,
                info.cast(),
                size as u32,
            )
            .map_err(std::io::Error::other)?;
        }
        self.path = path;
        Ok(())
    }

    fn keep(&self) -> std::io::Result<()> {
        let file = self
            .file
            .as_ref()
            .ok_or_else(|| std::io::Error::other("Closed update"))?;
        let info = FILE_DISPOSITION_INFO_EX {
            Flags: FILE_DISPOSITION_FLAG_ON_CLOSE,
        };
        // SAFETY: clears this held handle's delete-on-close state only after the user requests Restart.
        unsafe {
            SetFileInformationByHandle(
                HANDLE(file.as_raw_handle()),
                FileDispositionInfoEx,
                std::ptr::from_ref(&info).cast(),
                size_of::<FILE_DISPOSITION_INFO_EX>() as u32,
            )
        }
        .map_err(std::io::Error::other)
    }
}
impl Drop for Part {
    fn drop(&mut self) {
        if let Some(file) = &self.file {
            let info = FILE_DISPOSITION_INFO { DeleteFile: true };
            // SAFETY: marks this exact held file for deletion on close, even if a path was changed externally.
            let _ = unsafe {
                SetFileInformationByHandle(
                    HANDLE(file.as_raw_handle()),
                    FileDispositionInfo,
                    std::ptr::from_ref(&info).cast(),
                    size_of::<FILE_DISPOSITION_INFO>() as u32,
                )
            };
        }
    }
}

/// The folder ROQA runs from.
fn folder() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.to_path_buf())
}

/// Why a download ended without a verified file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fail {
    Download,
    Verify,
    Cancelled,
    /// The verified file could not take the running one's place.
    Swap,
}

/// Streams `manifest`'s file into `part`, following at most 3 redirects to the asset hosts by hand, hashing as it
/// arrives and stopping at its size; `percent` follows the bytes.
fn asset_request(
    url: &str,
    due: Instant,
    cancel: &AtomicBool,
) -> Result<crate::weather_os::Response, Fail> {
    let (mut host, mut path) = https(url)
        .filter(|(h, _)| *h == "github.com")
        .map(|(h, p)| (h.to_owned(), p.to_owned()))
        .ok_or(Fail::Verify)?;
    for _ in 0..=3 {
        if cancel.load(Ordering::Relaxed) {
            return Err(Fail::Cancelled);
        }
        let answer = request_until(&host, &path, false, Some(due)).map_err(|_| Fail::Download)?;
        match answer.status {
            200 => return Ok(answer),
            301 | 302 | 303 | 307 | 308 => {
                let location = answer.location().ok_or(Fail::Download)?;
                let (h, p) = asset_redirect(&location).ok_or(Fail::Verify)?;
                (host, path) = (h.to_owned(), p.to_owned());
            }
            _ => return Err(Fail::Download),
        }
    }
    Err(Fail::Download)
}

fn download(
    manifest: &Manifest,
    part: &mut Part,
    cancel: &AtomicBool,
    percent: &AtomicU8,
    wake: &dyn Fn(),
) -> Result<(), Fail> {
    let due = Instant::now() + DOWNLOAD_TIME;
    let response = asset_request(&manifest.url, due, cancel)?;
    receive(manifest, part, cancel, percent, wake, due, |chunk| {
        response.read(chunk).map_err(|_| Fail::Download)
    })
}

fn receive(
    manifest: &Manifest,
    part: &mut Part,
    cancel: &AtomicBool,
    percent: &AtomicU8,
    wake: &dyn Fn(),
    due: Instant,
    mut read: impl FnMut(&mut [u8]) -> Result<usize, Fail>,
) -> Result<(), Fail> {
    let mut sha = Sha::new().ok_or(Fail::Download)?;
    let file = part.file.as_mut().ok_or(Fail::Download)?;
    let (mut got, mut chunk, mut shown) = (0u64, vec![0u8; 64 * 1024], 0u8);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Fail::Cancelled);
        }
        if Instant::now() >= due {
            return Err(Fail::Download);
        }
        // Read at most one byte beyond the signed size, to detect oversize without buffering the body.
        let cap = (manifest.size - got + 1).min(chunk.len() as u64) as usize;
        let read = read(&mut chunk[..cap])?;
        if Instant::now() >= due {
            return Err(Fail::Download);
        }
        if read == 0 {
            break;
        }
        got += read as u64;
        if got > manifest.size {
            return Err(Fail::Verify);
        }
        if !sha.add(&chunk[..read]) || file.write_all(&chunk[..read]).is_err() {
            return Err(Fail::Download);
        }
        let now = (got * 100 / manifest.size) as u8;
        if now >= shown.saturating_add(5) {
            shown = now;
            percent.store(now, Ordering::Relaxed);
            wake();
        }
    }
    if cancel.load(Ordering::Relaxed) {
        return Err(Fail::Cancelled);
    }
    percent.store(101, Ordering::Relaxed);
    wake();
    file.flush().map_err(|_| Fail::Download)?;
    if got != manifest.size || sha.finish() != Some(manifest.sha256) {
        return Err(Fail::Verify);
    }
    Ok(())
}

/// Renames the running `exe` to `old` and the verified `part` to `exe`; when the second rename fails the first is
/// undone, so the running ROQA keeps working.
#[expect(
    clippy::disallowed_methods,
    reason = "the user-requested verified update swaps executable names on the same volume and rolls back on failure"
)]
fn swap_files(exe: &Path, part: &mut Part, old: &Path) -> std::io::Result<()> {
    // Never overwrite a backup still in use or owned by an earlier update.
    if old.exists() {
        return Err(std::io::Error::other("Previous update still present"));
    }
    std::fs::rename(exe, old)?;
    if let Err(error) = part.rename(exe) {
        std::fs::rename(old, exe)?;
        return Err(error);
    }
    Ok(())
}

#[expect(
    clippy::disallowed_methods,
    reason = "rolls back the executable names if launching the verified replacement fails"
)]
fn install(
    part: &mut Part,
    exe: &Path,
    launch: impl FnOnce(&Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let original = part.path.clone();
    let old = exe.with_file_name("roqa.old.exe");
    swap_files(exe, part, &old)?;
    // Windows cannot map an executable while its write handle is open. The verified file has already been renamed.
    part.file = None;
    if let Err(error) = launch(exe) {
        std::fs::rename(exe, &original)?;
        std::fs::rename(old, exe)?;
        let _ = std::fs::remove_file(original);
        return Err(error);
    }
    Ok(())
}

/// A restarted process waits for its predecessor off the UI thread, before creating windows or taking admission.
#[expect(
    clippy::disallowed_methods,
    reason = "startup waits for the predecessor before any UI or message loop exists"
)]
pub fn wait_for_previous(pid: u32) -> bool {
    use windows::Win32::System::Threading::*;
    // SAFETY: only SYNCHRONIZE is requested; the process handle is closed exactly once.
    unsafe {
        let process = match OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            Ok(process) => process,
            Err(error) => return error.code() == windows::Win32::Foundation::E_INVALIDARG,
        };
        let ended =
            WaitForSingleObject(process, 30_000) == windows::Win32::Foundation::WAIT_OBJECT_0;
        let _ = windows::Win32::Foundation::CloseHandle(process);
        ended
    }
}

/// The old ROQA a Restart left behind; it may still be closing, so a failure is retried at the check.
pub fn remove_old() {
    if let Some(folder) = folder() {
        let _ = std::fs::remove_file(folder.join("roqa.old.exe"));
    }
}

/// What a worker reports.
enum Event {
    Checked(Result<Option<(Manifest, bool)>, ()>),
    Downloaded(Result<Part, Fail>),
}

/// Where the update stands this run.
#[derive(Default)]
pub enum Stage {
    #[default]
    Idle,
    Checking,
    Current,
    CheckFailed,
    /// A newer version, and whether ROQA's folder can be written (else Update opens the release page).
    Offer(Manifest, bool),
    Getting(Manifest),
    Ready(Manifest, Part),
    /// The offer stays, so it can be tried again.
    Failed(Fail, Manifest),
}

/// The host's update state; the generation drops a worker's answer once the switch turned off or a download was
/// cancelled.
pub struct Updater {
    pub stage: Stage,
    /// The notice step last shown, so Later is not undone by the same step coming back.
    pub announced: Option<crate::power::Step>,
    generation: u64,
    checked: bool,
    due: Option<Instant>,
    host: u32,
    done: Sender<(u64, Event)>,
    results: Receiver<(u64, Event)>,
    cancel: Arc<AtomicBool>,
    percent: Arc<AtomicU8>,
    enabled: bool,
    /// The new ROQA waits for this one to quit.
    pub restarting: bool,
}

impl Updater {
    pub fn new(on: bool, now: Instant) -> Self {
        let (done, results) = channel(usize::MAX);
        Self {
            stage: Stage::Idle,
            restarting: false,
            announced: None,
            generation: 0,
            checked: false,
            due: on.then(|| now + CHECK_AFTER),
            // SAFETY: plain query of the calling thread's id.
            host: unsafe { windows::Win32::System::Threading::GetCurrentThreadId() },
            done,
            results,
            cancel: Arc::new(AtomicBool::new(false)),
            percent: Arc::new(AtomicU8::new(0)),
            enabled: on,
        }
    }

    /// The switch. Off drops everything (a downloaded file is deleted), so on checks again.
    pub fn switch(&mut self, on: bool, now: Instant) -> bool {
        if self.enabled == on {
            return false;
        }
        self.enabled = on;
        if !on {
            self.stop();
            self.stage = Stage::Idle;
            self.due = None;
            self.announced = None;
        } else if self.due.is_none() {
            self.due = Some(now);
        }
        true
    }

    /// Check now or Try again in About, once the last check has its answer.
    pub fn check_again(&mut self, now: Instant) {
        if matches!(self.stage, Stage::Current | Stage::CheckFailed) {
            self.due = Some(now);
        }
    }

    /// Ends the work in flight: its answer will be dropped.
    fn stop(&mut self) {
        self.generation += 1;
        self.cancel.store(true, Ordering::Relaxed);
        self.cancel = Arc::new(AtomicBool::new(false));
    }

    pub fn due(&self) -> Option<Instant> {
        self.due
    }

    fn spawn(&self, job: impl FnOnce(&dyn Fn()) -> Event + Send + 'static) {
        let (done, host, generation) = (self.done.clone(), self.host, self.generation);
        let wake = move || {
            let _ = crate::native_window::post_wake(host, WAKE);
        };
        let spawned = std::thread::Builder::new()
            .name("roqa-update".into())
            .spawn({
                let done = done.clone();
                move || {
                    let event = job(&wake);
                    if done.send((generation, event)).is_ok() {
                        wake();
                    }
                }
            });
        if spawned.is_err() {
            let event = if matches!(self.stage, Stage::Getting(_)) {
                Event::Downloaded(Err(Fail::Download))
            } else {
                Event::Checked(Err(()))
            };
            let _ = done.send((generation, event));
        }
    }

    /// Starts the due check, takes the workers' answers; true when the stage changed.
    pub fn tick(&mut self, now: Instant) -> bool {
        let mut changed = false;
        if let Some(due) = self.due.filter(|due| now >= *due) {
            if now - due > CHECK_AFTER {
                // The PC slept through it: the network needs the moment it gets at start.
                self.due = Some(now + CHECK_AFTER);
                return false;
            }
            self.due = None;
            self.checked = true;
            self.stage = Stage::Checking;
            changed = true;
            self.spawn(|_| Event::Checked(check()));
        }
        while let Ok((generation, event)) = self.results.try_recv() {
            if generation != self.generation {
                continue; // a Part dropped here is deleted
            }
            changed |= self.land(event, now);
        }
        changed
    }

    fn land(&mut self, event: Event, now: Instant) -> bool {
        match event {
            Event::Checked(result) => {
                if !matches!(result, Ok(Some(_))) {
                    self.due = Some(now + CHECK_AGAIN);
                }
                self.stage = match result {
                    Ok(Some((manifest, writable))) => Stage::Offer(manifest, writable),
                    Ok(None) => Stage::Current,
                    Err(()) => Stage::CheckFailed,
                }
            }
            Event::Downloaded(result) => {
                let Stage::Getting(manifest) = std::mem::take(&mut self.stage) else {
                    return true;
                };
                self.stage = match result {
                    Ok(part) => Stage::Ready(manifest, part),
                    Err(fail) => Stage::Failed(fail, manifest),
                };
            }
        }
        true
    }

    /// The download's progress in percent.
    pub fn percent(&self) -> u8 {
        self.percent.load(Ordering::Relaxed)
    }

    /// Update or Try again: downloads the offered version, or, in a folder ROQA cannot write to, opens the release
    /// page.
    pub fn start(&mut self) -> bool {
        let (manifest, writable) = match std::mem::take(&mut self.stage) {
            Stage::Offer(manifest, writable) => (manifest, writable),
            Stage::Failed(_, manifest) => (manifest, true),
            other => {
                self.stage = other;
                return false;
            }
        };
        if !writable {
            crate::launch::open(
                crate::launch::Target::new(format!("https://github.com/{REPO}/releases/latest")),
                crate::launch::Failure::Say(crate::launch::COULD_NOT),
            );
            self.stage = Stage::Offer(manifest, writable);
            return false;
        }
        self.percent = Arc::new(AtomicU8::new(0));
        let (cancel, percent, job) = (self.cancel.clone(), self.percent.clone(), manifest.clone());
        self.stage = Stage::Getting(manifest);
        self.spawn(move |wake| {
            remove_old(); // a leftover one makes the swap fail
            let result = folder()
                .and_then(|folder| Part::create(&folder).ok())
                .ok_or(Fail::Download)
                .and_then(|mut part| {
                    download(&job, &mut part, &cancel, &percent, wake).map(|()| part)
                });
            Event::Downloaded(result)
        });
        true
    }

    /// Cancel during the download: the file is deleted and the offer comes back.
    pub fn cancel(&mut self) -> bool {
        let Stage::Getting(manifest) = std::mem::take(&mut self.stage) else {
            return false;
        };
        self.stop();
        self.stage = Stage::Offer(manifest, true);
        true
    }

    /// Restart: swaps the verified file in and asks for the new ROQA once this one quits; false (and Failed) when a
    /// rename failed, with the running ROQA left as it was.
    pub fn restart(&mut self) -> bool {
        let Stage::Ready(manifest, mut part) = std::mem::take(&mut self.stage) else {
            return false;
        };
        let result = std::env::current_exe().and_then(|exe| {
            install(&mut part, &exe, |exe| {
                std::process::Command::new(exe)
                    .arg(UPDATED)
                    .arg(std::process::id().to_string())
                    .spawn()
                    .map(|_| ())
            })
        });
        self.restarting = result.is_ok();
        if !self.restarting {
            self.stage = Stage::Failed(Fail::Swap, manifest);
        }
        self.restarting
    }

    /// The notice for this stage: its step and copy (7 words or fewer a line).
    pub fn notice(&self) -> Option<(crate::power::Step, String)> {
        use crate::power::Step;
        Some(match &self.stage {
            Stage::Offer(manifest, writable) => (
                if *writable {
                    Step::Offer
                } else {
                    Step::OpenRelease
                },
                format!("ROQA {} is ready\nTakes a few seconds.", manifest.version),
            ),
            Stage::Getting(_) if self.percent() > 100 => (
                Step::Checking,
                "Checking the update\nMaking sure it is genuine.".into(),
            ),
            Stage::Getting(_) => (Step::Getting(self.percent()), "Getting the update".into()),
            Stage::Ready(..) => (Step::Ready, "Update checked\nRestart to finish.".into()),
            Stage::Failed(fail, _) => {
                let what = match fail {
                    Fail::Verify => "Couldn't verify the update",
                    Fail::Swap => "Couldn't replace the old version",
                    Fail::Download | Fail::Cancelled => "Couldn't download the update",
                };
                (
                    Step::Failed,
                    format!("{what}\nTry again in Settings, About."),
                )
            }
            _ => return None,
        })
    }

    /// The About row: its words and its button (empty for none).
    pub fn about(&self) -> (String, &'static str) {
        let current = env!("CARGO_PKG_VERSION");
        match &self.stage {
            Stage::Idle if self.enabled => ("Checking for updates.".into(), ""),
            Stage::Idle => (String::new(), ""),
            Stage::Checking => ("Checking for updates.".into(), ""),
            Stage::Current => ("You're up to date.".into(), "Check now"),
            Stage::CheckFailed => ("Couldn't check for updates.".into(), "Try again"),
            Stage::Offer(manifest, writable) => (
                format!("ROQA {} is ready.\nYou have {current}.", manifest.version),
                if *writable {
                    "Update"
                } else {
                    "Open release page"
                },
            ),
            Stage::Getting(_) if self.percent() > 100 => ("Checking the update.".into(), ""),
            Stage::Getting(_) => ("Getting the update.".into(), "Cancel"),
            Stage::Ready(..) => ("Update checked.\nRestart to finish.".into(), "Restart"),
            Stage::Failed(Fail::Swap, _) => {
                ("Couldn't replace the old version.".into(), "Try again")
            }
            Stage::Failed(..) => ("Couldn't download the update.".into(), "Try again"),
        }
    }
}

impl Drop for Updater {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// The worker's check: the signed manifest from the latest release, then whether ROQA's folder can take the file.
fn check() -> Result<Option<(Manifest, bool)>, ()> {
    remove_old();
    let path = format!("/{REPO}/releases/latest/download/roqa-update.txt");
    let text = get("github.com", &path, MANIFEST_MAX).map_err(|_| ())?;
    let Some(manifest) = accept(&text, &PUBLIC_KEY, env!("CARGO_PKG_VERSION"))? else {
        return Ok(None);
    };
    let writable = folder().is_some_and(|folder| Part::create(&folder).is_ok());
    Ok(Some((manifest, writable)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A throwaway test key pair's public point (its private half was discarded after signing `SIGNED`).
    const TEST_KEY: [u8; 64] = [
        0xd1, 0x57, 0x5c, 0x8e, 0x71, 0xf1, 0x76, 0xe7, 0x17, 0x43, 0x0d, 0xc9, 0xfb, 0xc1, 0x99,
        0xcd, 0x40, 0xf0, 0x67, 0xff, 0x9c, 0x71, 0x1b, 0x1e, 0x94, 0xfa, 0x9a, 0x20, 0x4f, 0x7b,
        0xd1, 0x1e, 0xa6, 0x2a, 0x34, 0x39, 0x1c, 0xd0, 0x04, 0xed, 0xa9, 0x76, 0x94, 0x37, 0x33,
        0x6a, 0x05, 0x1e, 0x2b, 0xbb, 0xf5, 0x32, 0xdb, 0xa6, 0x88, 0x49, 0x8f, 0x57, 0x24, 0x70,
        0xb7, 0xb4, 0xf0, 0x4d,
    ];
    const BODY: &str = "roqa-update 1\nversion 9.9.9\nsize 1234\nsha256 abababababababababababababababababababababababababababababababab\nurl https://github.com/AhmedGamalFarouk/ROQA/releases/download/v9.9.9/roqa.exe\n";
    const SIG: &str =
        "XjOoxE+5l+6ig9V/CVoJMqUM748XPvk4N6IajMfobbO7jFEXJsgYcsrA0RlSlpG0uPHPq9YtF6yRoi43MAW9Og==";

    fn signed() -> String {
        format!("{BODY}sig {SIG}\n")
    }

    #[test]
    fn a_signed_manifest_verifies_and_a_flipped_byte_or_wrong_key_does_not() {
        let text = signed();
        let manifest = accept(&text, &TEST_KEY, "0.1.0").unwrap().unwrap();
        assert_eq!((manifest.version.as_str(), manifest.size), ("9.9.9", 1234));
        assert_eq!(accept(&text, &TEST_KEY, "9.9.9"), Ok(None), "not newer");
        assert_eq!(
            accept(&text.replacen("1234", "1235", 1), &TEST_KEY, "0.1.0"),
            Err(())
        );
        let mut sig = base64(SIG).unwrap();
        sig[10] ^= 1;
        assert!(!verify(&TEST_KEY, BODY.as_bytes(), &sig));
        // The standard P-256 generator is another valid public point (test-only private scalar 1).
        let mut wrong = [0u8; 64];
        wrong[..32].copy_from_slice(
            &hex32("6b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296").unwrap(),
        );
        wrong[32..].copy_from_slice(
            &hex32("4fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5").unwrap(),
        );
        assert_eq!(accept(&text, &wrong, "0.1.0"), Err(()));
        assert_eq!(
            accept(&text, &PUBLIC_KEY, "0.1.0"),
            Err(()),
            "the release key rejects a test-key signature"
        );
    }

    #[test]
    fn malformed_manifests_are_refused() {
        let good = signed();
        assert!(parse(&good).is_some());
        for bad in [
            good.replace("roqa-update 1", "roqa-update 2"),
            good.replace("version 9.9.9", "version 9.9"),
            good.replace("version 9.9.9", "version 9.9.9-beta"),
            good.replace("size 1234", "size 99999999"),
            good.replace("size 1234", "size 0"),
            good.replace("size 1234", "size +1234"),
            good.replace("version 9.9.9", "version 09.9.9"),
            format!("{good}extra line\n"),
            good.replace("sig ", "sig A"),
            good.replace("sha256 ab", "sha256 zz"),
            good.replace("sha256 abab", "sha256 ab"),
            good.replace("url https://github.com", "url http://github.com"),
            good.replace("url https://github.com", "url https://evil.example"),
            good.replace("url ", "extra line\nurl "),
            good.replace("sig ", "nosig "),
            format!("{good}{}", "x".repeat(MANIFEST_MAX)),
        ] {
            assert!(parse(&bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(newer("0.2.0", "0.1.0") && newer("0.10.0", "0.9.9") && newer("1.0.0", "0.99.99"));
        assert!(!newer("0.1.0", "0.1.0") && !newer("0.0.9", "0.1.0") && !newer("x", "0.1.0"));
    }

    #[test]
    fn redirects_only_reach_the_asset_hosts() {
        assert!(asset_redirect("https://objects.githubusercontent.com/a/b").is_some());
        assert!(asset_redirect("https://release-assets.githubusercontent.com/x").is_some());
        for bad in [
            "http://objects.githubusercontent.com/a",
            "https://objects.githubusercontent.com.evil.com/a",
            "https://evil.com/objects.githubusercontent.com",
            "https://user@objects.githubusercontent.com/a",
            "https://objects.githubusercontent.com:8443/a",
        ] {
            assert!(asset_redirect(bad).is_none(), "{bad}");
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("roqa-update-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "scratch executable fixtures for swap and rollback tests"
    )]
    fn a_part_file_is_deleted_unless_swapped_and_a_failed_swap_rolls_back() {
        let dir = scratch("swap");
        let part = Part::create(&dir).unwrap();
        let path = part.path.clone();
        assert!(path.exists());
        drop(part);
        assert!(
            !path.exists(),
            "a size or hash mismatch, a cancel or a quit deletes it"
        );
        let (exe, old) = (dir.join("roqa.exe"), dir.join("roqa.old.exe"));
        std::fs::write(&exe, b"old").unwrap();
        // The second rename fails (no file): the running exe is put back.
        let mut missing = Part {
            path: dir.join("missing.part"),
            file: None,
        };
        assert!(swap_files(&exe, &mut missing, &old).is_err());
        assert_eq!(std::fs::read(&exe).unwrap(), b"old");
        assert!(!old.exists());
        // A held part file can be swapped in.
        let mut part = Part::create(&dir).unwrap();
        part.file.as_mut().unwrap().write_all(b"new").unwrap();
        swap_files(&exe, &mut part, &old).unwrap();
        part.file = None;
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
        assert_eq!(std::fs::read(&old).unwrap(), b"old");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sha256_matches_the_known_digest() {
        let mut sha = Sha::new().unwrap();
        assert!(sha.add(b"abc"));
        let digest = sha.finish().unwrap();
        assert_eq!(digest[..4], [0xba, 0x78, 0x16, 0xbf], "SHA-256 of abc");
    }

    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "the test tries foreign rename/write access against a locked scratch update"
    )]
    fn rejected_downloads_delete_the_part_and_verified_bytes_stay_locked() {
        use std::io::Read;
        let dir = scratch("download");
        let mut hash = Sha::new().unwrap();
        assert!(hash.add(b"abc"));
        let manifest = Manifest {
            version: "9.9.9".into(),
            size: 3,
            sha256: hash.finish().unwrap(),
            url: String::new(),
        };
        for (body, expected) in [
            (b"ab".as_slice(), Err(Fail::Verify)),
            (b"abcd", Err(Fail::Verify)),
            (b"abd", Err(Fail::Verify)),
            (b"abc", Ok(())),
        ] {
            let mut bytes = body;
            let mut part = Part::create(&dir).unwrap();
            let path = part.path.clone();
            let result = receive(
                &manifest,
                &mut part,
                &AtomicBool::new(false),
                &AtomicU8::new(0),
                &|| {},
                Instant::now() + DOWNLOAD_TIME,
                |chunk| bytes.read(chunk).map_err(|_| Fail::Download),
            );
            assert_eq!(result, expected);
            // Neither replacing the path nor opening it for writing can change the verified file.
            assert!(std::fs::rename(&path, dir.join("stolen")).is_err());
            assert!(std::fs::OpenOptions::new().write(true).open(&path).is_err());
            drop(part);
            assert!(!path.exists());
        }
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn cancellation_and_total_deadline_stop_before_reading() {
        let dir = scratch("cancel");
        let manifest = parse(&signed()).unwrap().0;
        for (cancel, due, expected) in [
            (true, Instant::now() + DOWNLOAD_TIME, Fail::Cancelled),
            (false, Instant::now(), Fail::Download),
        ] {
            let mut part = Part::create(&dir).unwrap();
            let path = part.path.clone();
            assert_eq!(
                receive(
                    &manifest,
                    &mut part,
                    &AtomicBool::new(cancel),
                    &AtomicU8::new(0),
                    &|| {},
                    due,
                    |_| panic!("must stop before reading")
                ),
                Err(expected)
            );
            drop(part);
            assert!(!path.exists());
        }
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "scratch executable bytes for the failed-launch rollback test"
    )]
    fn a_failed_launch_restores_the_running_executable() {
        let dir = scratch("launch");
        let exe = dir.join("roqa.exe");
        std::fs::write(&exe, b"old").unwrap();
        let mut part = Part::create(&dir).unwrap();
        part.file.as_mut().unwrap().write_all(b"new").unwrap();
        let original = part.path.clone();
        assert!(
            install(&mut part, &exe, |_| Err(std::io::Error::other(
                "launch refused"
            )))
            .is_err()
        );
        assert_eq!(std::fs::read(&exe).unwrap(), b"old");
        assert!(!original.exists());
        assert!(!dir.join("roqa.old.exe").exists());
        drop(part);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn switching_off_drops_a_ready_file_and_a_late_download() {
        let now = Instant::now();
        let dir = scratch("late");
        let mut updater = Updater::new(true, now);
        updater.checked = true;
        let ready = Part::create(&dir).unwrap();
        let ready_path = ready.path.clone();
        updater.stage = Stage::Ready(parse(&signed()).unwrap().0, ready);
        let generation = updater.generation;
        let late = Part::create(&dir).unwrap();
        let late_path = late.path.clone();
        updater.switch(false, now);
        assert!(!ready_path.exists());
        updater
            .done
            .send((generation, Event::Downloaded(Ok(late))))
            .unwrap();
        assert!(!updater.tick(now));
        assert!(!late_path.exists());
        updater.switch(true, now);
        assert_eq!(
            updater.due(),
            Some(now),
            "the dropped offer is asked for again"
        );
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn a_failed_update_keeps_its_offer_and_can_be_tried_again() {
        let now = Instant::now();
        // An address that is refused before any connection.
        let manifest = Manifest {
            url: String::new(),
            ..parse(&signed()).unwrap().0
        };
        for (fail, title, line) in [
            (
                Fail::Download,
                "Couldn't download the update",
                "Couldn't download the update.",
            ),
            (
                Fail::Verify,
                "Couldn't verify the update",
                "Couldn't download the update.",
            ),
            (
                Fail::Swap,
                "Couldn't replace the old version",
                "Couldn't replace the old version.",
            ),
        ] {
            let mut updater = Updater::new(true, now);
            updater.checked = true;
            updater.stage = Stage::Getting(manifest.clone());
            updater
                .done
                .send((updater.generation, Event::Downloaded(Err(fail))))
                .unwrap();
            assert!(updater.tick(now));
            assert_eq!(updater.about(), (line.to_owned(), "Try again"));
            let (step, text) = updater.notice().unwrap();
            assert_eq!(step, crate::power::Step::Failed);
            assert_eq!(text, format!("{title}\nTry again in Settings, About."));
            assert!(updater.start(), "Try again downloads again");
            assert!(matches!(&updater.stage, Stage::Getting(again) if *again == manifest));
        }
    }

    #[test]
    fn a_finished_check_can_be_asked_for_again_but_an_offer_is_not_dropped_for_one() {
        let now = Instant::now();
        for (stage, words, button) in [
            (Stage::Current, "You're up to date.", "Check now"),
            (
                Stage::CheckFailed,
                "Couldn't check for updates.",
                "Try again",
            ),
        ] {
            let mut updater = Updater::new(true, now);
            (updater.stage, updater.due) = (stage, None);
            assert_eq!(updater.about(), (words.to_owned(), button));
            updater.check_again(now);
            assert_eq!(updater.due(), Some(now));
        }
        let mut updater = Updater::new(true, now);
        updater.stage = Stage::Offer(parse(&signed()).unwrap().0, true);
        updater.due = None;
        updater.check_again(now);
        assert_eq!(updater.due(), None);
    }

    #[test]
    fn a_check_that_offers_nothing_is_made_again_a_day_later_and_not_the_moment_the_pc_wakes() {
        let now = Instant::now();
        let land = |answer| {
            let mut updater = Updater::new(true, now);
            updater.due = None;
            let landed = (updater.generation, Event::Checked(answer));
            updater.done.send(landed).unwrap();
            assert!(updater.tick(now));
            updater
        };
        let manifest = parse(&signed()).unwrap().0;
        assert_eq!(land(Ok(Some((manifest, true)))).due(), None);
        assert_eq!(land(Err(())).due(), Some(now + CHECK_AGAIN));
        let mut updater = land(Ok(None));
        assert_eq!(updater.due(), Some(now + CHECK_AGAIN));
        // It was due while the PC slept: the network is not back yet.
        let woke = now + CHECK_AGAIN + Duration::from_secs(3600);
        assert!(!updater.tick(woke));
        assert_eq!(updater.due(), Some(woke + CHECK_AFTER));
    }

    #[test]
    fn the_switch_off_drops_a_check_in_flight_by_generation() {
        let now = Instant::now();
        let mut updater = Updater::new(true, now);
        assert_eq!(updater.due(), Some(now + CHECK_AFTER));
        let generation = updater.generation;
        updater.switch(false, now);
        assert_eq!(updater.due(), None);
        let manifest = parse(&signed()).unwrap().0;
        updater
            .done
            .send((generation, Event::Checked(Ok(Some((manifest, true))))))
            .ok();
        assert!(!updater.tick(now), "the late answer is dropped");
        assert!(matches!(updater.stage, Stage::Idle));
        updater.switch(true, now);
        assert_eq!(updater.due(), Some(now), "on mid-run: one check now");
    }
}
