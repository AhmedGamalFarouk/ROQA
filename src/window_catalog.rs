use crate::chan::{Receiver, Sender, TryRecvError, channel};
use crate::{
    catalog_timing::{CatalogTiming, RESULT_WAIT},
    diagnostics,
    window_model::{ScanSchedule, Snapshot, SourceStats, WindowModel},
    window_source,
};
use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering},
    },
    thread::{self, JoinHandle},
    time::Instant,
};
use windows::{
    Win32::{
        Foundation::{E_FAIL, HWND, LPARAM, WPARAM},
        System::{
            Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize},
            Threading::{GetCurrentProcessId, GetCurrentThreadId},
        },
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
            WindowsAndMessaging::*,
        },
    },
    core::{Error, Result},
};

const DIRTY: u32 = WM_APP + 10;
const COMPLETE: u32 = WM_APP + 11;
const FRAME: u32 = WM_APP + 12;
/// The foreground window whose own move or resize is heard, and how many were (see `moved`).
static WATCHED: AtomicUsize = AtomicUsize::new(0);
static FRAMES: AtomicU64 = AtomicU64::new(0);
static FRAME_POSTED: AtomicBool = AtomicBool::new(false);
static TARGET: AtomicU32 = AtomicU32::new(0);
static NOTIFIED: AtomicBool = AtomicBool::new(false);
const RING_CAPACITY: usize = 256;
static HANDLES: [AtomicUsize; RING_CAPACITY] = [const { AtomicUsize::new(0) }; RING_CAPACITY];
static HANDLE_COUNT: AtomicUsize = AtomicUsize::new(0);
static OVERFLOW: AtomicBool = AtomicBool::new(false);
struct Request {
    generation: u64,
    full: bool,
    handles: Vec<usize>,
}

unsafe extern "system" fn changed(
    _: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _: u32,
    time: u32,
) {
    if event == EVENT_OBJECT_CREATE {
        crate::keys::created(hwnd, object);
    }
    if event < EVENT_OBJECT_CREATE || (object == 0 && child == 0) {
        crate::anchored::event(event, hwnd, time);
        if event == EVENT_OBJECT_SHOW && !crate::anchored::tray_opening() {
            crate::taskbar::shown(hwnd);
        }
    }
    if event >= EVENT_OBJECT_CREATE && (object != 0 || child != 0) {
        return;
    }
    let target = TARGET.load(Ordering::Relaxed);
    if target == 0 {
        return;
    }
    let slot = HANDLE_COUNT.fetch_add(1, Ordering::Relaxed);
    if slot < RING_CAPACITY {
        HANDLES[slot].store(hwnd.0 as usize, Ordering::Relaxed);
    } else {
        OVERFLOW.store(true, Ordering::Relaxed);
    }
    if !NOTIFIED.swap(true, Ordering::Relaxed) {
        #[expect(
            clippy::disallowed_methods,
            reason = "worker wake of the host thread; scalar message, moves to a window post if a modal loop can drop it"
        )]
        // SAFETY: scalar-only notification; no window memory or retained callback data. No panicking operations.
        if unsafe { PostThreadMessageW(target, DIRTY, WPARAM(0), LPARAM(0)) }.is_err() {
            NOTIFIED.store(false, Ordering::Relaxed);
        }
    }
}

/// A window moved, resized, maximized or restored: counted, and one wake posted until it is read.
unsafe extern "system" fn moved(
    _: HWINEVENTHOOK,
    _: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if object != 0 || child != 0 || hwnd.0 as usize != WATCHED.load(Ordering::Relaxed) {
        return;
    }
    FRAMES.fetch_add(1, Ordering::Relaxed);
    let target = TARGET.load(Ordering::Relaxed);
    if target != 0 && !FRAME_POSTED.swap(true, Ordering::Relaxed) {
        #[expect(
            clippy::disallowed_methods,
            reason = "worker wake of the host thread; scalar message, moves to a window post if a modal loop can drop it"
        )]
        // SAFETY: scalar-only notification; no window memory or retained callback data. No panicking operations.
        if unsafe { PostThreadMessageW(target, FRAME, WPARAM(0), LPARAM(0)) }.is_err() {
            FRAME_POSTED.store(false, Ordering::Relaxed);
        }
    }
}

/// Bumps whenever the foreground window's own frame changed; the host adds it to the catalog generation.
pub fn frames() -> u64 {
    // Read on every pass: a dropped post must not stop the next frame change from waking the host.
    FRAME_POSTED.store(false, Ordering::Relaxed);
    FRAMES.load(Ordering::Relaxed)
}

pub(crate) struct Hook(HWINEVENTHOOK);
impl Hook {
    fn release(&mut self) -> Result<()> {
        if !self.0.0.is_null() {
            // SAFETY: unhook runs on the registering UI thread, once for this owned registration.
            unsafe {
                UnhookWinEvent(self.0).ok()?;
            }
            self.0 = HWINEVENTHOOK::default();
        }
        Ok(())
    }
}
impl Drop for Hook {
    fn drop(&mut self) {
        if let Err(error) = self.release() {
            eprintln!("Window event cleanup: {error}");
        }
    }
}

/// A native tray may be placed again by Windows; hear its source thread only while it is open.
pub fn popup_locations(key: crate::window_model::WindowKey) -> Result<Hook> {
    let mut process = 0;
    // SAFETY: scalar identity query, followed by an out-of-context hook on this UI thread.
    let thread =
        unsafe { GetWindowThreadProcessId(HWND(key.handle as *mut _), Some(&mut process)) };
    if thread == 0 || process != key.process {
        return Err(Error::new(E_FAIL, "Tray popup identity changed"));
    }
    // SAFETY: out-of-context events stay on this UI thread; the returned Hook owns unregistration.
    let hook = unsafe {
        SetWinEventHook(
            EVENT_OBJECT_LOCATIONCHANGE,
            EVENT_OBJECT_LOCATIONCHANGE,
            None,
            Some(changed),
            process,
            thread,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };
    if hook.0.is_null() {
        return Err(Error::from_thread());
    }
    Ok(Hook(hook))
}

pub struct Catalog {
    hooks: Vec<Hook>,
    /// Location events of the foreground window's thread only: a global location hook would hear every caret
    /// and cursor of every window.
    place: Hook,
    requests: Option<Sender<Request>>,
    results: Option<Receiver<Snapshot>>,
    worker: Option<JoinHandle<()>>,
    cancel: Arc<AtomicBool>,
    timing: CatalogTiming,
    schedule: ScanSchedule,
    model: WindowModel,
    scans: u64,
    discarded: u64,
    invalidations: u64,
    reconciliations: u64,
    diagnostics: Option<PathBuf>,
    pending: BTreeSet<usize>,
    full: bool,
    source_stats: SourceStats,
}
impl Catalog {
    pub fn create(diagnostics: Option<PathBuf>) -> Result<Self> {
        // SAFETY: caller already owns HWNDs/a message queue and pumps it throughout this lifetime.
        let target = unsafe { GetCurrentThreadId() };
        if TARGET
            .compare_exchange(0, target, Ordering::Relaxed, Ordering::Relaxed)
            .is_err()
        {
            return Err(Error::new(E_FAIL, "A window catalog already exists."));
        }
        NOTIFIED.store(false, Ordering::Relaxed);
        HANDLE_COUNT.store(0, Ordering::Relaxed);
        OVERFLOW.store(false, Ordering::Relaxed);
        WATCHED.store(0, Ordering::Relaxed);
        FRAME_POSTED.store(false, Ordering::Relaxed);
        let mut catalog = Self {
            hooks: Vec::new(),
            place: Hook(HWINEVENTHOOK::default()),
            requests: None,
            results: None,
            worker: None,
            cancel: Arc::new(AtomicBool::new(false)),
            timing: CatalogTiming::new(),
            schedule: ScanSchedule::default(),
            model: WindowModel::default(),
            scans: 0,
            discarded: 0,
            invalidations: 0,
            reconciliations: 0,
            diagnostics,
            pending: BTreeSet::new(),
            full: true,
            source_stats: SourceStats::default(),
        };
        let (request_tx, request_rx) = channel::<Request>(1);
        let (result_tx, result_rx) = channel(1);
        let cancel = Arc::clone(&catalog.cancel);
        catalog.worker = Some(
            thread::Builder::new()
                .name("roqa-window-source".into())
                .spawn(move || {
                    // SAFETY: worker-owned MTA for shell window-property reads, balanced on this thread below.
                    // Without it, AppUserModelID lookups fail and grouping falls back to executables.
                    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
                    let mut source = window_source::SourceState::default();
                    while let Ok(request) = request_rx.recv() {
                        if cancel.load(Ordering::Relaxed) {
                            break;
                        }
                        let snapshot = source.reconcile(
                            request.generation,
                            request.full,
                            request.handles,
                            &cancel,
                        );
                        if cancel.load(Ordering::Relaxed) || result_tx.send(snapshot).is_err() {
                            break;
                        }
                        // SAFETY: scalar wake for the owning thread. A missed wake is recovered by reconciliation.
                        #[expect(clippy::disallowed_methods, reason = "worker wake of the host thread; scalar message, moves to a window post if a modal loop can drop it")]
                        let _ =
                            unsafe { PostThreadMessageW(target, COMPLETE, WPARAM(0), LPARAM(0)) };
                    }
                    drop(source); // its virtual-desktop manager is a COM object
                    if com {
                        // SAFETY: balances the successful initialization above; the source's COM object is released.
                        unsafe { CoUninitialize() };
                    }
                })
                .map_err(|error| {
                    Error::new(E_FAIL, format!("Window worker startup failed: {error}"))
                })?,
        );
        catalog.requests = Some(request_tx);
        catalog.results = Some(result_rx);
        for (first, last) in [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MENUSTART, EVENT_SYSTEM_MENUPOPUPEND),
            // A window dropped onto or off the dock: auto-hide re-reads at once (`dock_tuck`).
            (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_OBJECT_CREATE, EVENT_OBJECT_HIDE),
            (EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE),
            (EVENT_OBJECT_STATECHANGE, EVENT_OBJECT_STATECHANGE),
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
        ] {
            // SAFETY: out-of-context notifications, no DLL injection or input interception; UI-thread message delivery.
            let hook = unsafe {
                SetWinEventHook(
                    first,
                    last,
                    None,
                    Some(changed),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                )
            };
            if hook.0.is_null() {
                return Err(Error::new(E_FAIL, "Window event subscription failed."));
            }
            catalog.hooks.push(Hook(hook));
        }
        catalog.follow()?;
        catalog.schedule.invalidate();
        catalog.request()?;
        Ok(catalog)
    }
    /// Hears the foreground window's own frame changes: moves the location hook to its thread when the
    /// foreground changed. ROQA's own windows keep the last one.
    fn follow(&mut self) -> Result<()> {
        // SAFETY: scalar foreground and thread queries.
        let (window, process, thread) = unsafe {
            let window = GetForegroundWindow();
            let mut process = 0;
            let thread = GetWindowThreadProcessId(window, Some(&mut process));
            (window, process, thread)
        };
        let watched = window.0 as usize;
        // SAFETY: scalar process id query.
        let own = unsafe { GetCurrentProcessId() };
        if watched == WATCHED.load(Ordering::Relaxed) || (watched != 0 && process == own) {
            return Ok(());
        }
        self.place.release()?;
        WATCHED.store(watched, Ordering::Relaxed);
        if watched != 0 {
            // SAFETY: out-of-context notification for one thread, no DLL injection; delivered on this UI thread.
            let hook = unsafe {
                SetWinEventHook(
                    EVENT_OBJECT_LOCATIONCHANGE,
                    EVENT_OBJECT_LOCATIONCHANGE,
                    None,
                    Some(moved),
                    process,
                    thread,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                )
            };
            self.place = Hook(hook); // a refused hook only loses the in-place resize; the catalog events remain
        }
        Ok(())
    }
    pub fn model(&self) -> &WindowModel {
        &self.model
    }
    pub fn message(&mut self, message: &MSG) -> Result<bool> {
        if !message.hwnd.0.is_null() {
            return Ok(false);
        }
        let now = Instant::now();
        match message.message {
            DIRTY => self.drain_ingress(now),
            FRAME => FRAME_POSTED.store(false, Ordering::Relaxed),
            COMPLETE => self.collect(now)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn drain_ingress(&mut self, now: Instant) {
        let (handles, overflow) = take_ingress();
        if handles.is_empty() && !overflow {
            return;
        }
        self.invalidations += 1;
        self.full |= overflow;
        for handle in handles {
            if self.pending.len() < 512 {
                self.pending.insert(handle);
            } else {
                self.full = true;
            }
        }
        self.schedule.invalidate();
        self.timing.event(now);
    }
    pub fn service(&mut self) -> Result<()> {
        self.service_at(Instant::now())
    }
    fn service_at(&mut self, now: Instant) -> Result<()> {
        // WinEvent callbacks and this drain run on the same thread, including recovery after a lost wake.
        self.drain_ingress(now);
        self.follow()?;
        self.collect(now)?;
        if self.timing.repair_due(now) {
            self.reconciliations += 1;
            self.full = true;
            self.schedule.invalidate();
            self.timing.arm(now);
        }
        if self.timing.refresh_due(now) {
            self.request()?;
        }
        Ok(())
    }
    pub fn wait_milliseconds(&self) -> u32 {
        let wait = self.timing.wait_milliseconds(Instant::now());
        if self.schedule.running() {
            wait.min(RESULT_WAIT)
        } else {
            wait
        }
    }
    fn request(&mut self) -> Result<()> {
        if let Some(generation) = self.schedule.request() {
            let sender = self
                .requests
                .as_ref()
                .ok_or_else(|| Error::new(E_FAIL, "Window worker is stopped."))?;
            let request = Request {
                generation,
                full: std::mem::replace(&mut self.full, false),
                handles: std::mem::take(&mut self.pending).into_iter().collect(),
            };
            sender.try_send(request).map_err(|error| {
                Error::new(E_FAIL, format!("Window worker request failed: {error}"))
            })?;
            self.scans += 1;
        }
        Ok(())
    }
    fn collect(&mut self, now: Instant) -> Result<()> {
        loop {
            let Some(receiver) = &self.results else {
                break;
            };
            let snapshot = match receiver.try_recv() {
                Ok(snapshot) => snapshot,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    return Err(Error::new(
                        E_FAIL,
                        "Window worker disconnected unexpectedly.",
                    ));
                }
            };
            self.source_stats = snapshot.stats;
            if self.schedule.complete(snapshot.generation) {
                let complete = snapshot.complete;
                self.model.apply(snapshot);
                self.timing.completed(complete, now);
                if !complete {
                    self.full = true;
                    self.schedule.invalidate();
                }
                self.write_diagnostics(false)?;
            } else {
                self.discarded += 1;
            }
        }
        // Every follow-up observes the same debounce as event-triggered work.
        if self.schedule.has_pending() {
            self.timing.arm(now);
        }
        Ok(())
    }
    /// Settings changed the opt-in report file (`None` stops writing it).
    pub fn set_diagnostics(&mut self, path: Option<PathBuf>) {
        self.diagnostics = path;
    }
    pub fn shutdown(&mut self) -> Result<()> {
        TARGET.store(0, Ordering::Relaxed);
        let mut failure = None;
        for hook in &mut self.hooks {
            if let Err(error) = hook.release() {
                failure = Some(error);
            }
        }
        self.hooks.clear();
        failure = self.place.release().err().or(failure);
        WATCHED.store(0, Ordering::Relaxed);
        self.cancel.store(true, Ordering::Relaxed);
        self.requests.take();
        self.results.take(); // Release a worker blocked sending its single bounded result before joining.
        if let Some(worker) = self.worker.take()
            && worker.join().is_err()
        {
            failure = Some(Error::new(E_FAIL, "Window worker panicked."));
        }
        if let Some(error) = failure {
            return Err(error);
        }
        self.write_diagnostics(true)
    }
    fn write_diagnostics(&self, stopped: bool) -> Result<()> {
        let Some(path) = &self.diagnostics else {
            return Ok(());
        };
        // Explicit opt-in only; the redacted format lives in `diagnostics`.
        let view = diagnostics::CatalogView {
            model: &self.model,
            stats: self.source_stats,
            scans: self.scans,
            discarded: self.discarded,
            invalidations: self.invalidations,
            reconciliations: self.reconciliations,
            hooks: self.hooks.len(),
        };
        diagnostics::write(
            path,
            diagnostics::report(&view, &diagnostics::Counters::read(), stopped),
        )
    }
}
impl Drop for Catalog {
    fn drop(&mut self) {
        if let Err(error) = self.shutdown() {
            eprintln!("Window catalog cleanup: {error}");
        }
    }
}
// Out-of-context callbacks are delivered on the registering UI thread; no callback can
// interleave these swaps unless this helper starts pumping messages (which it must not).
fn take_ingress() -> (Vec<usize>, bool) {
    NOTIFIED.store(false, Ordering::Relaxed);
    let count = HANDLE_COUNT.swap(0, Ordering::Relaxed);
    let overflow = OVERFLOW.swap(false, Ordering::Relaxed) || count > RING_CAPACITY;
    let handles = HANDLES
        .iter()
        .take(count.min(RING_CAPACITY))
        .map(|slot| slot.swap(0, Ordering::Relaxed))
        .filter(|handle| *handle != 0)
        .collect();
    (handles, overflow)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lost_wakes_overflow_followup_repair_and_disconnect_need_no_timer_message() {
        let now = Instant::now();
        let (request_tx, request_rx) = channel(1);
        let (result_tx, result_rx) = channel(1);
        let mut catalog = Catalog {
            hooks: Vec::new(),
            place: Hook(HWINEVENTHOOK::default()),
            requests: Some(request_tx),
            results: Some(result_rx),
            worker: None,
            cancel: Arc::new(AtomicBool::new(false)),
            timing: CatalogTiming::new(),
            schedule: ScanSchedule::default(),
            model: WindowModel::default(),
            scans: 0,
            discarded: 0,
            invalidations: 0,
            reconciliations: 0,
            diagnostics: None,
            pending: BTreeSet::new(),
            full: false,
            source_stats: SourceStats::default(),
        };
        // No native Catalog exists in unit tests. This is the only test owning callback statics.
        NOTIFIED.store(true, Ordering::Relaxed);
        HANDLE_COUNT.store(RING_CAPACITY + 7, Ordering::Relaxed);
        for (index, slot) in HANDLES.iter().enumerate() {
            slot.store(index + 1, Ordering::Relaxed);
        }
        catalog.service_at(now).unwrap();
        assert!(!NOTIFIED.load(Ordering::Relaxed));
        assert!(catalog.full);
        assert_eq!(catalog.pending.len(), RING_CAPACITY);
        let (handles, overflow) = take_ingress();
        assert!(handles.is_empty() && !overflow);
        let fifty = std::time::Duration::from_millis(50);
        catalog.service_at(now + fifty).unwrap();
        let request = request_rx.try_recv().unwrap();
        assert!(request.full);
        assert_eq!(request.handles.len(), RING_CAPACITY);
        catalog.schedule.invalidate();
        result_tx
            .send(Snapshot {
                generation: request.generation,
                stats: SourceStats::default(),
                windows: Vec::new(),
                complete: true,
                reason: None,
            })
            .unwrap();
        // Lost COMPLETE: the outer-loop service still publishes, then batches the pending update.
        catalog.service_at(now + fifty).unwrap();
        assert_eq!(catalog.model.generation, request.generation);
        assert!(request_rx.try_recv().is_err());
        catalog.service_at(now + fifty + fifty).unwrap();
        let followup = request_rx.try_recv().unwrap();
        assert!(!followup.full);
        result_tx
            .send(Snapshot {
                generation: followup.generation,
                stats: SourceStats::default(),
                windows: Vec::new(),
                complete: false,
                reason: Some("injected incomplete scan".into()),
            })
            .unwrap();
        catalog.service_at(now + fifty + fifty).unwrap();
        catalog
            .service_at(now + std::time::Duration::from_millis(1099))
            .unwrap();
        assert!(request_rx.try_recv().is_err());
        catalog
            .service_at(now + std::time::Duration::from_millis(1100))
            .unwrap();
        let retry = request_rx.try_recv().unwrap();
        assert!(retry.full);
        result_tx
            .send(Snapshot {
                generation: retry.generation,
                stats: SourceStats::default(),
                windows: Vec::new(),
                complete: true,
                reason: None,
            })
            .unwrap();
        catalog
            .service_at(now + std::time::Duration::from_secs(30))
            .unwrap();
        assert_eq!(catalog.reconciliations, 1);
        catalog
            .service_at(now + std::time::Duration::from_secs(30) + fifty)
            .unwrap();
        let repair = request_rx.try_recv().unwrap();
        assert!(repair.full);
        assert!(
            catalog.wait_milliseconds() <= RESULT_WAIT,
            "a lost COMPLETE is read within 30 s"
        );
        result_tx
            .send(Snapshot {
                generation: repair.generation,
                stats: SourceStats::default(),
                windows: Vec::new(),
                complete: true,
                reason: None,
            })
            .unwrap();
        catalog
            .service_at(now + std::time::Duration::from_secs(31))
            .unwrap();
        assert_eq!(
            catalog.wait_milliseconds(),
            u32::MAX,
            "a complete scan and no event since: no wake is due"
        );
        drop(result_tx);
        assert!(
            catalog
                .service_at(now + std::time::Duration::from_secs(60))
                .is_err()
        );
    }
}
