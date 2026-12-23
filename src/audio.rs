//! The default render endpoint's master volume and mute, for the media panel's volume row, and its
//! peak meter, for the visualizer.
//!
//! Core Audio starts the first time a media notch is shown and stays bound until shutdown. Its
//! callbacks may run on any Core Audio thread: they only set a dirty bit and post one scalar wake,
//! so they never block, panic, register or unregister. Every bind, read and write happens on the
//! host (STA) thread.
//!
//! While a volume pill shows, the mixer also watches the default output's app sessions (new ones,
//! each one's state and level), so its rows follow apps that start or stop sound.
use crate::{icons::IconPixels, window_source::process_executable};
use std::cell::{Cell, RefCell};
use std::sync::{
    Arc,
    atomic::{AtomicU32, AtomicU64, Ordering},
};
use windows::{
    Win32::{
        Foundation::PROPERTYKEY,
        Media::Audio::{
            AUDIO_VOLUME_NOTIFICATION_DATA, AudioSessionDisconnectReason, AudioSessionState,
            AudioSessionStateActive, DEVICE_STATE, DEVICE_STATE_ACTIVE, EDataFlow, ERole,
            Endpoints::{
                IAudioEndpointVolume, IAudioEndpointVolumeCallback,
                IAudioEndpointVolumeCallback_Impl, IAudioMeterInformation,
            },
            IAudioSessionControl, IAudioSessionControl2, IAudioSessionEnumerator,
            IAudioSessionEvents, IAudioSessionEvents_Impl, IAudioSessionManager2,
            IAudioSessionNotification, IAudioSessionNotification_Impl, IMMDevice,
            IMMDeviceEnumerator, IMMEndpoint, IMMNotificationClient, IMMNotificationClient_Impl,
            ISimpleAudioVolume, MMDeviceEnumerator, eConsole, eRender,
        },
        System::{
            Com::{
                CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ,
                StructuredStorage::PropVariantToStringAlloc,
            },
            Threading::GetCurrentThreadId,
        },
        UI::WindowsAndMessaging::WM_APP,
    },
    core::{BOOL, GUID, Interface, PCWSTR, Ref, Result, implement},
};

/// The visualizer's bar count: one per meter sample, oldest first.
pub const BARS: usize = 5;
/// Index of the mute toggle, after the three media controls, in drawing, focus and UIA order.
pub const MUTE: usize = 3;
/// Thread message that only wakes the host loop; the pending work is in `Wake::dirty`.
const WAKE: u32 = WM_APP + 51;
/// The default endpoint may have changed: bind it again.
const REBIND: u32 = 1;
/// The bound endpoint's level or mute changed: read it again.
const VOLUME: u32 = 2;
/// With `VOLUME`: the change was made by something other than ROQA (a volume key, another app).
const EXTERNAL: u32 = 4;
/// An app session appeared, started or stopped sound, or went away: the watch is rebuilt.
const SESSIONS: u32 = 8;
/// An app's level or mute changed outside ROQA: the mixer reads its rows again.
const APP_LEVEL: u32 = 16;
/// An output was added, removed or changed state: the media panel's output line reads the list again.
const OUTPUTS: u32 = 32;
/// Event context of ROQA's own changes. Their notifications wake nothing: the setter already
/// queued its own re-read.
const ECHO: GUID = GUID::from_u128(0x9d8f3897_b1df_4a66_add8_1c91eefc0f51);

/// What the volume row shows: the whole percent, as Windows shows it, and mute. The bar and the
/// accessible name are drawn from this alone, so a smaller change repaints nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Level {
    pub percent: u8,
    pub muted: bool,
}

/// The most render endpoints the slider's device list shows.
const MAX_DEVICES: usize = 8;
/// `PKEY_Device_FriendlyName`, as a constant of our own rather than the whole function-discovery feature.
const FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};

/// An active render endpoint: its ID, its name, and whether it is the default now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub current: bool,
}

/// The most apps the mixer lists.
const MAX_APPS: usize = 6;

/// An app with sound playing on the default output. Its session interfaces are held only while a
/// volume pill or list shows it; `Audio::apps_epoch` says when the rows must be read again.
pub struct App {
    pub name: String,
    /// The lowercase executable path, which is also the icon's identity.
    pub path: String,
    /// Filled in by the host's icon service once the icon arrives.
    pub icon: Option<std::sync::Arc<IconPixels>>,
    pub percent: u8,
    pub muted: bool,
    /// One app can own several sessions (a browser's tabs); they move together.
    volumes: Vec<ISimpleAudioVolume>,
}
impl App {
    /// Sets every session's level and unmutes, as the master slider does.
    pub fn set(&mut self, percent: u8) {
        self.percent = percent.min(100);
        // SAFETY: host-thread calls on live session interfaces.
        let set = self.volumes.iter().try_for_each(|volume| unsafe {
            volume.SetMasterVolume(f32::from(self.percent) / 100.0, &ECHO)?;
            volume.SetMute(false, &ECHO)
        });
        match set {
            Ok(()) => self.muted = false,
            Err(error) => eprintln!("Audio: app level: {error}"),
        }
    }
    pub fn toggle_mute(&mut self) {
        // SAFETY: as in `set`.
        let set = self
            .volumes
            .iter()
            .try_for_each(|volume| unsafe { volume.SetMute(!self.muted, &ECHO) });
        match set {
            Ok(()) => self.muted = !self.muted,
            Err(error) => eprintln!("Audio: app mute: {error}"),
        }
    }
}

/// An app's name from its executable path: the file name without `.exe`, first letter raised.
// shortcut: the file name, not the product name ("Msedge"); read the version resource if that looks wrong.
fn app_name(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let stem = file.strip_suffix(".exe").unwrap_or(file);
    let mut letters = stem.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

/// The sessions currently making sound on `device`, one entry per app, by name, bounded.
///
/// # Safety
/// Host thread, on a live device.
unsafe fn playing_apps(device: &IMMDevice) -> Result<Vec<App>> {
    let mut apps: Vec<App> = Vec::new();
    // SAFETY: per the contract; every interface is released when it drops.
    unsafe {
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        let sessions: IAudioSessionEnumerator = manager.GetSessionEnumerator()?;
        for index in 0..sessions.GetCount()? {
            let Ok(control) = sessions.GetSession(index) else {
                continue;
            };
            if control.GetState() != Ok(AudioSessionStateActive) {
                continue;
            }
            let (Ok(detail), Ok(volume)) = (
                control.cast::<IAudioSessionControl2>(),
                control.cast::<ISimpleAudioVolume>(),
            ) else {
                continue;
            };
            // S_OK means this is the system sounds session.
            if detail.IsSystemSoundsSession().0 == 0 {
                continue;
            }
            let Some(path) = detail.GetProcessId().ok().and_then(process_executable) else {
                continue;
            };
            if let Some(app) = apps.iter_mut().find(|app| app.path == path) {
                app.volumes.push(volume);
            } else if let (Ok(level), Ok(muted)) = (volume.GetMasterVolume(), volume.GetMute()) {
                apps.push(App {
                    name: app_name(&path),
                    path,
                    icon: None,
                    percent: percent(level),
                    muted: muted.as_bool(),
                    volumes: vec![volume],
                });
            }
        }
    }
    apps.sort_by(|a, b| a.name.cmp(&b.name));
    apps.truncate(MAX_APPS);
    Ok(apps)
}

/// `(id, name)` pairs as enumerated, bounded, with the one equal to `default` marked current.
/// The output line's text: the default output's name while there are two or more to choose from.
fn playing_on(devices: &[Device]) -> Option<String> {
    let current = devices.iter().find(|device| device.current);
    current
        .filter(|_| devices.len() > 1)
        .map(|device| device.name.clone())
}

fn mark_current(found: Vec<(String, String)>, default: Option<&str>) -> Vec<Device> {
    found
        .into_iter()
        .take(MAX_DEVICES)
        .map(|(id, name)| Device {
            current: default == Some(id.as_str()),
            id,
            name,
        })
        .collect()
}

/// Shifts the oldest sample out and `peak`, clamped to 0..=1, in as the newest.
fn push(peaks: &mut [f32; BARS], peak: f32) {
    peaks.rotate_left(1);
    peaks[BARS - 1] = if peak.is_nan() {
        0.0
    } else {
        peak.clamp(0.0, 1.0)
    };
}

/// Whether setting the level from the notch also unmutes: a level the user picks is meant to be
/// heard (user decision, 2026-11-11).
fn unmutes(shown: Level) -> bool {
    shown.muted
}

fn percent(scalar: f32) -> u8 {
    (scalar.clamp(0.0, 1.0) * 100.0).round() as u8
}

/// A nonzero FNV-1a hash of an endpoint ID, so callbacks can compare IDs without locking.
fn id_hash(id: &[u16]) -> u64 {
    let hash = id.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &unit| {
        (hash ^ u64::from(unit)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    hash.max(1)
}

/// Whether a device change can affect the bound endpoint: any change while none is known (`bound`
/// 0), or one whose ID is unknown or the bound one's. Other devices' changes bind nothing new.
fn affects(bound: u64, changed: Option<u64>) -> bool {
    bound == 0 || changed.is_none_or(|changed| changed == bound)
}

/// The only state callbacks touch.
struct Wake {
    dirty: AtomicU32,
    /// `id_hash` of the bound endpoint, or 0 while none is.
    bound: AtomicU64,
    host: u32,
}
impl Wake {
    /// `raise(REBIND)` for a change to endpoint `id`, unless it cannot concern the bound one.
    fn rebind_for(&self, id: &PCWSTR) {
        // SAFETY: Core Audio passes a NUL-terminated endpoint ID valid for this call; null is skipped.
        let changed = (!id.is_null()).then(|| id_hash(unsafe { id.as_wide() }));
        if affects(self.bound.load(Ordering::Relaxed), changed) {
            self.raise(REBIND);
        }
    }
    /// Callback side; posts only when no wake is pending already. A lost post leaves the bit set
    /// for the loop's next finite deadline (the clock's, at most a minute).
    fn raise(&self, bit: u32) {
        if self.dirty.fetch_or(bit, Ordering::Relaxed) == 0 {
            // A window post, so a message box or menu loop does not drop it (`native_window::post_wake`).
            let _ = crate::native_window::post_wake(self.host, WAKE);
        }
    }
}

#[implement(IMMNotificationClient)]
struct DeviceEvents(Arc<Wake>);
impl IMMNotificationClient_Impl for DeviceEvents_Impl {
    // The bound endpoint changing state, or any device while none is bound, may need a new bind;
    // other devices (capture, Bluetooth flurries) change nothing. A default switch is the next event.
    fn OnDeviceStateChanged(&self, id: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        self.0.rebind_for(id);
        self.0.raise(OUTPUTS);
        Ok(())
    }
    fn OnDeviceAdded(&self, id: &PCWSTR) -> Result<()> {
        self.0.rebind_for(id);
        self.0.raise(OUTPUTS);
        Ok(())
    }
    fn OnDeviceRemoved(&self, id: &PCWSTR) -> Result<()> {
        self.0.rebind_for(id);
        self.0.raise(OUTPUTS);
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> {
        // Only the default console render endpoint is bound; other flows and roles change nothing.
        if flow == eRender && role == eConsole {
            self.0.raise(REBIND);
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

#[implement(IAudioEndpointVolumeCallback)]
struct VolumeEvents(Arc<Wake>);
impl IAudioEndpointVolumeCallback_Impl for VolumeEvents_Impl {
    fn OnNotify(&self, data: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        // SAFETY: Core Audio's notification data is valid for this call; a null one still wakes.
        let echo = unsafe { data.as_ref() }.is_some_and(|data| data.guidEventContext == ECHO);
        if !echo {
            self.0.raise(VOLUME | EXTERNAL);
        }
        Ok(())
    }
}

#[implement(IAudioSessionNotification)]
struct NewSessions(Arc<Wake>);
impl IAudioSessionNotification_Impl for NewSessions_Impl {
    fn OnSessionCreated(&self, _: Ref<IAudioSessionControl>) -> Result<()> {
        self.0.raise(SESSIONS);
        Ok(())
    }
}

#[implement(IAudioSessionEvents)]
struct SessionEvents(Arc<Wake>);
impl IAudioSessionEvents_Impl for SessionEvents_Impl {
    fn OnDisplayNameChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnIconPathChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnSimpleVolumeChanged(&self, _: f32, _: BOOL, context: *const GUID) -> Result<()> {
        // SAFETY: Core Audio's context GUID is valid for this call; a null one still wakes.
        if unsafe { context.as_ref() } != Some(&ECHO) {
            self.0.raise(APP_LEVEL);
        }
        Ok(())
    }
    fn OnChannelVolumeChanged(&self, _: u32, _: *const f32, _: u32, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnGroupingParamChanged(&self, _: *const GUID, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnStateChanged(&self, _: AudioSessionState) -> Result<()> {
        self.0.raise(SESSIONS);
        Ok(())
    }
    fn OnSessionDisconnected(&self, _: AudioSessionDisconnectReason) -> Result<()> {
        self.0.raise(SESSIONS);
        Ok(())
    }
}

/// The mixer's subscriptions on the default output: new sessions, and every session's state and
/// level. Dropping it unregisters each one, then releases.
struct Watch {
    manager: IAudioSessionManager2,
    created: IAudioSessionNotification,
    sessions: Vec<(IAudioSessionControl, IAudioSessionEvents)>,
}
impl Drop for Watch {
    fn drop(&mut self) {
        // SAFETY: host thread, outside any callback; each sink is the one registered on its object.
        unsafe {
            if let Err(error) = self.manager.UnregisterSessionNotification(&self.created) {
                eprintln!("Audio session event cleanup: {error}");
            }
            for (control, events) in &self.sessions {
                let _ = control.UnregisterAudioSessionNotification(events);
            }
        }
    }
}

/// Subscribes to `device`'s sessions. A session that cannot be watched is skipped; it still shows
/// when the rows are read again for another reason.
///
/// # Safety
/// Host thread, on a live device.
unsafe fn watch(device: &IMMDevice, wake: &Arc<Wake>) -> Result<Watch> {
    // SAFETY: per the contract; the sinks stay alive in `Watch` until they are unregistered.
    unsafe {
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        // Windows sends no new-session events before an enumerator was asked for once.
        manager.GetSessionEnumerator()?;
        let created: IAudioSessionNotification = NewSessions(Arc::clone(wake)).into();
        manager.RegisterSessionNotification(&created)?;
        let mut watch = Watch {
            manager,
            created,
            sessions: Vec::new(),
        };
        // Listed after registering, so a session born in between is not missed.
        let list = watch.manager.GetSessionEnumerator()?;
        for index in 0..list.GetCount()? {
            let Ok(control) = list.GetSession(index) else {
                continue;
            };
            let events: IAudioSessionEvents = SessionEvents(Arc::clone(wake)).into();
            if control.RegisterAudioSessionNotification(&events).is_ok() {
                watch.sessions.push((control, events));
            }
        }
        Ok(watch)
    }
}

/// The default output's watch, or `None` (logged) when there is none to watch.
fn open_watch(devices: Option<&Devices>, wake: &Arc<Wake>) -> Option<Watch> {
    let enumerator = &devices?.enumerator;
    // SAFETY: host-thread calls on the live enumerator and the device it returns.
    unsafe {
        enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .and_then(|device| watch(&device, wake))
            .inspect_err(|error| eprintln!("Audio: app sessions: {error}"))
            .ok()
    }
}

/// The device enumerator and its registered callback; dropping it unregisters, then releases.
struct Devices {
    enumerator: IMMDeviceEnumerator,
    events: IMMNotificationClient,
}
impl Drop for Devices {
    fn drop(&mut self) {
        // SAFETY: host thread, outside any callback; `events` is the client registered on it.
        if let Err(error) = unsafe {
            self.enumerator
                .UnregisterEndpointNotificationCallback(&self.events)
        } {
            eprintln!("Audio device event cleanup: {error}");
        }
    }
}

/// The bound endpoint's volume and its registered callback; dropping it unregisters, then releases
/// both and the endpoint's meter.
struct Endpoint {
    volume: IAudioEndpointVolume,
    events: IAudioEndpointVolumeCallback,
    /// `None` when the endpoint has no meter, or after a failed read until the next rebind.
    meter: Option<IAudioMeterInformation>,
}
impl Drop for Endpoint {
    fn drop(&mut self) {
        // SAFETY: host thread, outside any callback; `events` is the callback registered on it.
        if let Err(error) = unsafe { self.volume.UnregisterControlChangeNotify(&self.events) } {
            eprintln!("Audio volume event cleanup: {error}");
        }
    }
}

fn bind(devices: &IMMDeviceEnumerator, wake: &Arc<Wake>) -> Result<Endpoint> {
    let events: IAudioEndpointVolumeCallback = VolumeEvents(Arc::clone(wake)).into();
    // SAFETY: host-thread calls on live interfaces. The device is released here, on the host, and
    // `events` stays alive in `Endpoint` until it is unregistered.
    unsafe {
        let device = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let id = device.GetId()?;
        wake.bound.store(id_hash(id.as_wide()), Ordering::Relaxed);
        CoTaskMemFree(Some(id.0.cast_const().cast()));
        let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
        volume.RegisterControlChangeNotify(&events)?;
        // The volume row works without a meter; the visualizer then stays flat.
        let meter = device
            .Activate(CLSCTX_ALL, None)
            .inspect_err(|error| eprintln!("Audio: no peak meter: {error}"))
            .ok();
        Ok(Endpoint {
            volume,
            events,
            meter,
        })
    }
}

/// Whether endpoint `id` is still present and enabled; unknown counts as gone. Host thread.
fn active(enumerator: &IMMDeviceEnumerator, id: &str) -> bool {
    let wide = windows::core::HSTRING::from(id);
    // SAFETY: host-thread reads on a live enumerator and the device it returns; `wide` outlives the call.
    unsafe {
        enumerator
            .GetDevice(&wide)
            .and_then(|device| device.GetState())
    }
    .is_ok_and(|state| state == DEVICE_STATE_ACTIVE)
}

/// # Safety
/// Host thread, on a live device.
pub(crate) unsafe fn endpoint_id(device: &IMMDevice) -> Result<String> {
    // SAFETY: per the contract; the ID is copied and freed once.
    unsafe {
        let id = device.GetId()?;
        let text = id.to_string();
        CoTaskMemFree(Some(id.0.cast_const().cast()));
        text.map_err(|_| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))
    }
}

/// The endpoint's friendly name, such as "Speakers (Realtek Audio)"; `None` when unreadable.
///
/// # Safety
/// Host thread, on a live device.
pub(crate) unsafe fn endpoint_name(device: &IMMDevice) -> Option<String> {
    // SAFETY: per the contract; the property value owns its string and the copy is freed once.
    unsafe {
        let value = device
            .OpenPropertyStore(STGM_READ)
            .ok()?
            .GetValue(&FRIENDLY_NAME)
            .ok()?;
        let text = PropVariantToStringAlloc(&value).ok()?;
        let name = text.to_string().ok();
        CoTaskMemFree(Some(text.0.cast_const().cast()));
        name.filter(|name| !name.is_empty())
    }
}

/// A friendly name such as "Speakers (Realtek Audio)" made short for a pill: the part before the brackets
/// ("Speakers"), or with `inner` the part inside them ("Realtek Audio"); cut to 22 characters.
pub(crate) fn short_name(name: &str, inner: bool) -> String {
    let name = name.trim();
    let part = match name.split_once(" (") {
        Some((_, bracket)) if inner => bracket.strip_suffix(')').unwrap_or(bracket),
        Some((outer, _)) => outer,
        None => name,
    }
    .trim();
    let part = if part.is_empty() { name } else { part };
    if part.chars().count() > 22 {
        let kept: String = part.chars().take(21).collect();
        format!("{}\u{2026}", kept.trim_end())
    } else {
        part.to_owned()
    }
}

fn read(volume: &IAudioEndpointVolume) -> Result<Level> {
    // SAFETY: host-thread reads on the bound endpoint.
    unsafe {
        Ok(Level {
            percent: percent(volume.GetMasterVolumeLevelScalar()?),
            muted: volume.GetMute()?.as_bool(),
        })
    }
}

/// Host-thread owner of the Core Audio objects. Must be dropped on the host thread before its COM
/// apartment guard.
pub struct Audio {
    // Teardown is field order: the session and volume callbacks go before the device callback.
    watch: RefCell<Option<Watch>>,
    /// A volume pill wants the app sessions watched (even while `watch` could not be opened).
    watching: Cell<bool>,
    /// Bumped whenever the apps playing sound, or their levels, may have changed.
    apps_epoch: Cell<u32>,
    endpoint: Option<Endpoint>,
    devices: Option<Devices>,
    started: bool,
    /// `None` without a default render endpoint, or before the first bind.
    level: Option<Level>,
    /// The last `refresh` changed the level because of something other than ROQA.
    elsewhere: bool,
    /// ID of the last endpoint bound, kept across a failed bind, to tell a lost device from a choice.
    last: Option<String>,
    /// Sound moved here (a short name) because the last endpoint went away; taken by `moved`.
    moved: Option<String>,
    /// The output line's name (`playing_on`), read on device events only.
    output: Option<String>,
    /// The last `BARS` peak samples, oldest first; zero while the visualizer is stopped.
    peaks: [f32; BARS],
    wake: Arc<Wake>,
}
impl Audio {
    /// Idle until `start`; the calling thread is the host thread that `refresh` runs on.
    pub fn create() -> Self {
        Self {
            watch: RefCell::new(None),
            watching: Cell::new(false),
            apps_epoch: Cell::new(0),
            endpoint: None,
            devices: None,
            started: false,
            level: None,
            elsewhere: false,
            last: None,
            moved: None,
            output: None,
            peaks: [0.0; BARS],
            wake: Arc::new(Wake {
                dirty: AtomicU32::new(0),
                bound: AtomicU64::new(0),
                // SAFETY: reads this thread's ID; no pointers.
                host: unsafe { GetCurrentThreadId() },
            }),
        }
    }
    /// Subscribes to device changes once; the next `refresh` binds the default endpoint. A failure
    /// leaves the row unavailable until the next `reconnect` allows another try.
    pub fn start(&mut self) {
        if std::mem::replace(&mut self.started, true) {
            return;
        }
        let events: IMMNotificationClient = DeviceEvents(Arc::clone(&self.wake)).into();
        // SAFETY: host STA thread; `events` stays alive in `Devices` until it is unregistered.
        let devices = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.and_then(
            |enumerator: IMMDeviceEnumerator| {
                // SAFETY: as above.
                unsafe { enumerator.RegisterEndpointNotificationCallback(&events)? };
                Ok(Devices { enumerator, events })
            },
        );
        match devices {
            Ok(devices) => {
                self.devices = Some(devices);
                self.wake.dirty.fetch_or(REBIND, Ordering::Relaxed);
            }
            Err(error) => eprintln!("Audio: device events: {error}"),
        }
    }
    pub fn level(&self) -> Option<Level> {
        self.level
    }
    /// Whether the bound endpoint has a meter for `sample` to read.
    pub fn metered(&self) -> bool {
        self.endpoint
            .as_ref()
            .is_some_and(|endpoint| endpoint.meter.is_some())
    }
    pub fn peaks(&self) -> [f32; BARS] {
        self.peaks
    }
    /// Work is pending that no wake may have announced (see `Media::pending`).
    pub fn pending(&self) -> bool {
        self.wake.dirty.load(Ordering::Relaxed) != 0
    }
    /// After resume or an Explorer restart, binds the default endpoint and its meter again, as a
    /// device may have changed or been invalidated while events were missed. After a failed `start`
    /// (no enumerator, say while AudioSrv is down at logon), the next `start` tries again.
    pub fn reconnect(&mut self) {
        if self.devices.is_some() {
            self.wake.dirty.fetch_or(REBIND, Ordering::Relaxed);
        } else {
            self.started = false;
        }
    }
    /// Reads one endpoint-wide peak (all channels and apps, before volume) into the newest bar. A
    /// failed read drops the meter until the next rebind, so a lost device is not polled.
    pub fn sample(&mut self) {
        let Some(endpoint) = &mut self.endpoint else {
            return;
        };
        let Some(meter) = &endpoint.meter else {
            return;
        };
        // SAFETY: host-thread read on the bound endpoint's meter.
        let peak = unsafe { meter.GetPeakValue() }.unwrap_or_else(|error| {
            eprintln!("Audio: peak: {error}");
            endpoint.meter = None;
            0.0
        });
        push(&mut self.peaks, peak);
    }
    /// Flattens the bars, so a restarted visualizer never shows old samples.
    pub fn stop(&mut self) {
        self.peaks = [0.0; BARS];
    }
    /// Applies pending notifications; returns whether the shown level or output line changed. Without any it
    /// costs one atomic swap.
    pub fn refresh(&mut self) -> bool {
        self.elsewhere = false;
        let dirty = self.wake.dirty.swap(0, Ordering::Relaxed);
        if dirty == 0 {
            return false;
        }
        let before = self.level;
        if dirty & REBIND != 0 {
            // The old callback is unregistered before the new endpoint is bound.
            self.endpoint = None;
            self.wake.bound.store(0, Ordering::Relaxed);
            self.endpoint = self.devices.as_ref().and_then(|devices| {
                bind(&devices.enumerator, &self.wake)
                    .inspect_err(|error| eprintln!("Audio: no render endpoint: {error}"))
                    .ok()
            });
            self.stop();
            std::eprintln!("Audio: rebound, endpoint={}", self.endpoint.is_some());
            if let (Some(devices), Some((id, name))) = (&self.devices, self.bound_now()) {
                let gone = self
                    .last
                    .as_deref()
                    .is_some_and(|last| last != id && !active(&devices.enumerator, last));
                if gone {
                    self.moved = Some(short_name(&name, false));
                }
                self.last = Some(id);
            }
        }
        self.level = self.endpoint.as_ref().and_then(|endpoint| {
            read(&endpoint.volume)
                .inspect_err(|error| eprintln!("Audio: level: {error}"))
                .ok()
        });
        if self.watching.get() && dirty & (REBIND | SESSIONS | APP_LEVEL) != 0 {
            if dirty & (REBIND | SESSIONS) != 0 {
                // The old sinks are unregistered before the new ones; a rebind may be another device.
                let watch = self.watch.get_mut();
                *watch = None;
                *watch = open_watch(self.devices.as_ref(), &self.wake);
            }
            self.apps_epoch.set(self.apps_epoch.get().wrapping_add(1));
        }
        let changed = before != self.level;
        self.elsewhere = changed && dirty & EXTERNAL != 0 && dirty & REBIND == 0;
        let mut output = false;
        if dirty & (REBIND | OUTPUTS) != 0 {
            let now = playing_on(&self.devices());
            output = now != self.output;
            self.output = now;
        }
        changed || output
    }
    /// The output line's device name; none with fewer than two outputs.
    pub fn output(&self) -> Option<&str> {
        self.output.as_deref()
    }
    /// The default output after the one sound played on went away (headphones unplugged); once per move.
    pub fn moved(&mut self) -> Option<String> {
        self.moved.take()
    }
    /// The ID and friendly name of the default output just bound.
    fn bound_now(&self) -> Option<(String, String)> {
        self.endpoint.as_ref()?;
        let devices = self.devices.as_ref()?;
        // SAFETY: host-thread calls on the live enumerator.
        unsafe {
            let device = devices
                .enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .ok()?;
            let id = endpoint_id(&device).ok()?;
            Some((id, endpoint_name(&device).unwrap_or_default()))
        }
    }
    /// The last `refresh` saw the volume or mute change from outside ROQA (not a device switch).
    pub fn elsewhere(&self) -> bool {
        self.elsewhere
    }
    /// Sets the master volume, 0 to 1, as ROQA's own change, unmuting a muted endpoint; the next
    /// `refresh` reads the result. Like `toggle_mute`, it acts only while the row shows a level,
    /// never while it shows none.
    pub fn set(&self, scalar: f32) {
        if let (Some(endpoint), Some(level)) = (&self.endpoint, self.level) {
            // SAFETY: host-thread calls on the bound endpoint; `ECHO` outlives them.
            let set = unsafe {
                endpoint
                    .volume
                    .SetMasterVolumeLevelScalar(scalar, &ECHO)
                    .and_then(|()| {
                        if unmutes(level) {
                            endpoint.volume.SetMute(false, &ECHO)
                        } else {
                            Ok(())
                        }
                    })
            };
            self.changed(set);
        }
    }
    /// The active render endpoints and the default one (host thread). Empty before `start`, or when the
    /// enumerator fails, in which case the caller falls back to the Sound settings page.
    pub fn devices(&self) -> Vec<Device> {
        let Some(devices) = &self.devices else {
            return Vec::new();
        };
        // SAFETY: host-thread calls on the live enumerator; every string is freed once.
        unsafe {
            let default = devices
                .enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .and_then(|device| endpoint_id(&device))
                .ok();
            let found = devices
                .enumerator
                .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)
                .and_then(|list| {
                    (0..list.GetCount()?.min(MAX_DEVICES as u32))
                        .map(|index| {
                            let device = list.Item(index)?;
                            let id = endpoint_id(&device)?;
                            let name = endpoint_name(&device).unwrap_or_else(|| id.clone());
                            Ok((id, name))
                        })
                        .collect()
                });
            found
                .map(|found| mark_current(found, default.as_deref()))
                .inspect_err(|error| eprintln!("Audio: device list: {error}"))
                .unwrap_or_default()
        }
    }
    /// Watches the app sessions while `on` (a volume pill shows) and stops when it is not; the first
    /// call after a stop subscribes again and bumps `apps_epoch`. Host thread.
    pub fn watch_apps(&self, on: bool) {
        if !on {
            self.watching.set(false);
            *self.watch.borrow_mut() = None;
        } else if !self.watching.replace(true) {
            *self.watch.borrow_mut() = open_watch(self.devices.as_ref(), &self.wake);
            self.apps_epoch.set(self.apps_epoch.get().wrapping_add(1));
        }
    }
    /// Changes whenever `apps` may answer differently: compare it with the value the rows were read at.
    pub fn apps_epoch(&self) -> u32 {
        self.apps_epoch.get()
    }
    /// The apps playing sound on the default output now, asked once (host thread). Empty before
    /// `start` or when Windows will not say, which the list shows as nothing playing.
    pub fn apps(&self) -> Vec<App> {
        let Some(devices) = &self.devices else {
            return Vec::new();
        };
        // SAFETY: host-thread calls on the live enumerator and the device it returns.
        unsafe {
            devices
                .enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .and_then(|device| playing_apps(&device))
                .inspect_err(|error| eprintln!("Audio: app list: {error}"))
                .unwrap_or_default()
        }
    }
    /// Whether `id` is an output that is connected and enabled now; false before `start`. Host thread.
    pub fn connected(&self, id: &str) -> bool {
        let Some(devices) = &self.devices else {
            return false;
        };
        let wide = windows::core::HSTRING::from(id);
        // SAFETY: host-thread reads on a live enumerator and the device it returns; `wide` outlives the call.
        let flow = unsafe {
            devices
                .enumerator
                .GetDevice(&wide)
                .and_then(|device| device.cast::<IMMEndpoint>()?.GetDataFlow())
        };
        // A stored ID may come from a backup file: one that names a microphone is not an output.
        flow == Ok(eRender) && active(&devices.enumerator, id)
    }
    /// Sets the master volume of output `id`, or of the default one, and leaves its mute alone. Unlike `set` it
    /// reaches an output that became the default a moment ago, which is bound only at the next `refresh`.
    pub fn set_output(&self, id: Option<&str>, percent: u8) -> Result<()> {
        let devices = self
            .devices
            .as_ref()
            .ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?;
        // SAFETY: host-thread calls on the live enumerator and the device it returns; `ECHO` outlives them.
        unsafe {
            let device = match id {
                Some(id) => devices
                    .enumerator
                    .GetDevice(&windows::core::HSTRING::from(id))?,
                None => devices
                    .enumerator
                    .GetDefaultAudioEndpoint(eRender, eConsole)?,
            };
            let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            volume.SetMasterVolumeLevelScalar(f32::from(percent.min(100)) / 100.0, &ECHO)?;
        }
        self.changed(Ok(()));
        Ok(())
    }
    pub fn toggle_mute(&self) {
        if let (Some(endpoint), Some(level)) = (&self.endpoint, self.level) {
            // SAFETY: as in `set`.
            let set = unsafe { endpoint.volume.SetMute(!level.muted, &ECHO) };
            self.changed(set);
        }
    }
    /// Queues the re-read that the suppressed echo would have asked for.
    fn changed(&self, set: Result<()>) {
        if let Err(error) = set {
            eprintln!("Audio: set: {error}");
        }
        self.wake.dirty.fetch_or(VOLUME, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::{
        Win32::Media::Audio::{DEVICE_STATE_UNPLUGGED, eCapture, eCommunications, eMultimedia},
        core::w,
    };

    fn wake() -> Arc<Wake> {
        // Thread 0 has no queue, so the posts below fail harmlessly; only the bits matter.
        Arc::new(Wake {
            dirty: AtomicU32::new(0),
            bound: AtomicU64::new(0),
            host: 0,
        })
    }
    fn take(wake: &Wake) -> u32 {
        wake.dirty.swap(0, Ordering::Relaxed)
    }

    #[test]
    fn the_output_line_names_the_default_only_with_two_or_more_outputs() {
        let device = |name: &str, current| Device {
            id: name.into(),
            name: name.into(),
            current,
        };
        let long = "Headphones (WH-1000XM5 Wireless Noise Cancelling Stereo)";
        assert_eq!(playing_on(&[]), None, "none");
        assert_eq!(playing_on(&[device("Laptop speakers", true)]), None, "one");
        let two = [device("Laptop speakers", false), device(long, true)];
        assert_eq!(
            playing_on(&two).as_deref(),
            Some(long),
            "whole name; drawing trims"
        );
        assert_eq!(
            playing_on(&[device("A", false), device("B", false)]),
            None,
            "no default"
        );
    }

    #[test]
    fn a_pill_name_is_the_part_before_or_inside_the_brackets_and_cut() {
        assert_eq!(short_name("Speakers (Realtek(R) Audio)", false), "Speakers");
        assert_eq!(
            short_name("Headset (Jabra Evolve2 65)", true),
            "Jabra Evolve2 65"
        );
        assert_eq!(
            short_name("Microphone (Realtek(R) Audio)", true),
            "Realtek(R) Audio"
        );
        assert_eq!(short_name("DELL U2720Q", true), "DELL U2720Q");
        assert_eq!(
            short_name("Intel Smart Sound Technology Mic", false),
            "Intel Smart Sound Tec\u{2026}"
        );
        assert!(
            format!(
                "Sound now on {}",
                short_name("Speakers (Realtek(R) Audio)", false)
            )
            .split(' ')
            .count()
                <= 7
        );
    }

    #[test]
    fn only_the_default_console_render_endpoint_and_device_changes_rebind() {
        let wake = wake();
        let client: IMMNotificationClient = DeviceEvents(Arc::clone(&wake)).into();
        let id = PCWSTR::null();
        // SAFETY: calls into our own in-process callback object, which only touches `wake`.
        unsafe {
            client
                .OnDefaultDeviceChanged(eRender, eConsole, id)
                .unwrap();
            assert_eq!(take(&wake), REBIND);
            for (flow, role) in [
                (eRender, eMultimedia),
                (eRender, eCommunications),
                (eCapture, eConsole),
            ] {
                client.OnDefaultDeviceChanged(flow, role, id).unwrap();
                assert_eq!(take(&wake), 0);
            }
            client.OnDeviceRemoved(id).unwrap();
            assert_eq!(take(&wake), REBIND | OUTPUTS);
            client.OnDeviceAdded(id).unwrap();
            assert_eq!(take(&wake), REBIND | OUTPUTS);
            client
                .OnDeviceStateChanged(id, DEVICE_STATE_UNPLUGGED)
                .unwrap();
            assert_eq!(take(&wake), REBIND | OUTPUTS);
            client
                .OnPropertyValueChanged(id, PROPERTYKEY::default())
                .unwrap();
            assert_eq!(take(&wake), 0);
        }
    }

    #[test]
    fn other_devices_changes_do_not_rebind_and_a_failed_start_retries_on_reconnect() {
        let id = |text: &str| id_hash(&text.encode_utf16().collect::<Vec<_>>());
        assert_ne!(id("{a}"), id("{b}"));
        assert_ne!(id(""), 0);
        assert!(affects(0, Some(id("{a}"))));
        assert!(affects(id("{a}"), None));
        assert!(affects(id("{a}"), Some(id("{a}"))));
        assert!(!affects(id("{a}"), Some(id("{b}"))));
        let wake = wake();
        wake.bound.store(id("{bound}"), Ordering::Relaxed);
        let client: IMMNotificationClient = DeviceEvents(Arc::clone(&wake)).into();
        // SAFETY: calls into our own in-process callback object, which only touches `wake`.
        unsafe {
            client
                .OnDeviceStateChanged(w!("{other}"), DEVICE_STATE_UNPLUGGED)
                .unwrap();
            client.OnDeviceAdded(w!("{other}")).unwrap();
            client.OnDeviceRemoved(w!("{other}")).unwrap();
            // Only the output line reads the list again.
            assert_eq!(take(&wake), OUTPUTS);
            client
                .OnDeviceStateChanged(w!("{bound}"), DEVICE_STATE_UNPLUGGED)
                .unwrap();
            assert_eq!(take(&wake), REBIND | OUTPUTS);
            client.OnDeviceRemoved(w!("{bound}")).unwrap();
            assert_eq!(take(&wake), REBIND | OUTPUTS);
        }
        // Nothing bound: any device may be the one to bind.
        wake.bound.store(0, Ordering::Relaxed);
        // SAFETY: as above.
        unsafe { client.OnDeviceAdded(w!("{other}")).unwrap() };
        assert_eq!(take(&wake), REBIND | OUTPUTS);
        // A start that never got an enumerator is tried again, with no wake queued.
        let mut audio = Audio::create();
        audio.started = true;
        audio.reconnect();
        assert!(!audio.started && !audio.pending());
    }

    #[test]
    fn our_own_changes_echo_without_a_wake_and_others_wake() {
        let wake = wake();
        let callback: IAudioEndpointVolumeCallback = VolumeEvents(Arc::clone(&wake)).into();
        let mut data = AUDIO_VOLUME_NOTIFICATION_DATA {
            guidEventContext: ECHO,
            ..Default::default()
        };
        // SAFETY: our own callback object, given valid or null notification data.
        unsafe {
            callback.OnNotify(&mut data).unwrap();
            assert_eq!(take(&wake), 0);
            data.guidEventContext = GUID::zeroed();
            callback.OnNotify(&mut data).unwrap();
            assert_eq!(take(&wake), VOLUME | EXTERNAL);
            callback.OnNotify(std::ptr::null_mut()).unwrap();
            assert_eq!(take(&wake), VOLUME | EXTERNAL);
        }
    }

    #[test]
    fn only_a_whole_percent_or_mute_change_repaints() {
        assert_eq!(
            (percent(0.0), percent(1.0), percent(-1.0), percent(2.0)),
            (0, 100, 0, 100)
        );
        assert_eq!(percent(f32::NAN), 0);
        let shown = |scalar, muted| {
            Some(Level {
                percent: percent(scalar),
                muted,
            })
        };
        assert_eq!(shown(0.401, false), shown(0.399, false));
        assert_ne!(shown(0.40, false), shown(0.41, false));
        assert_ne!(shown(0.40, false), shown(0.40, true));
        // Without an endpoint, a wake re-reads nothing and repaints nothing.
        let mut audio = Audio::create();
        assert!(!audio.refresh());
        audio.wake.raise(VOLUME);
        assert!(!audio.refresh());
        audio.level = shown(0.4, false);
        audio.wake.raise(REBIND);
        assert!(audio.refresh()); // A lost endpoint hides the level.
        assert_eq!(audio.level(), None);
    }

    #[test]
    fn an_app_is_named_by_its_file_without_exe_and_capitalised() {
        assert_eq!(app_name(r"c:\program files\spotify\spotify.exe"), "Spotify");
        assert_eq!(app_name("vlc"), "Vlc");
        assert_eq!(app_name(""), "");
    }

    #[test]
    fn the_device_list_marks_the_default_and_stays_bounded() {
        let found = |n: usize| -> Vec<(String, String)> {
            (0..n)
                .map(|i| (format!("{{id{i}}}"), format!("Device {i}")))
                .collect()
        };
        let list = mark_current(found(3), Some("{id1}"));
        assert_eq!(
            list.iter().map(|d| d.current).collect::<Vec<_>>(),
            [false, true, false]
        );
        assert_eq!(list[1].name, "Device 1");
        // An unknown or missing default marks nothing; the list never exceeds the bound.
        assert!(
            mark_current(found(3), Some("{gone}"))
                .iter()
                .all(|d| !d.current)
        );
        assert!(mark_current(found(3), None).iter().all(|d| !d.current));
        assert_eq!(mark_current(found(20), None).len(), MAX_DEVICES);
        assert!(mark_current(Vec::new(), None).is_empty());
        // Without a started enumerator there is nothing to list.
        let idle = Audio::create();
        assert!(idle.devices().is_empty() && !idle.connected("{id1}"));
        assert!(idle.set_output(None, 40).is_err() && !idle.pending());
    }

    #[test]
    fn setting_the_level_unmutes_only_a_muted_endpoint() {
        let level = |muted| Level { percent: 40, muted };
        assert!(unmutes(level(true)));
        assert!(!unmutes(level(false)));
    }

    #[test]
    fn peaks_shift_the_oldest_out_clamp_and_reset_on_rebind() {
        let mut peaks = [0.0; BARS];
        for peak in [0.1, 0.2, 0.3, 0.4, 0.5, 0.6] {
            push(&mut peaks, peak);
        }
        assert_eq!(peaks, [0.2, 0.3, 0.4, 0.5, 0.6]);
        for peak in [-1.0, 2.0, f32::NAN] {
            push(&mut peaks, peak);
        }
        assert_eq!(peaks, [0.5, 0.6, 0.0, 1.0, 0.0]);
        // Without an endpoint there is no meter: sampling makes no call and shifts nothing.
        let mut audio = Audio::create();
        audio.peaks = peaks;
        assert!(!audio.metered());
        audio.sample();
        assert_eq!(audio.peaks(), peaks);
        audio.wake.raise(REBIND);
        audio.refresh();
        assert_eq!(audio.peaks(), [0.0; BARS]);
    }
}
