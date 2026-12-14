//! Microphone mute: the default recording devices' own mute (Windows' normal and calls defaults, one or two), for the notch's muted dot, a click on the mic dot and
//! Ctrl+Alt+M. One endpoint-volume callback and one device callback; like `audio.rs`, they only set a bit and post
//! one wake, and every bind, read and write happens on the host thread. No polling.

use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};
use windows::{
    Win32::{
        Foundation::PROPERTYKEY,
        Media::Audio::{
            AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE, EDataFlow, ERole,
            Endpoints::{
                IAudioEndpointVolume, IAudioEndpointVolumeCallback,
                IAudioEndpointVolumeCallback_Impl,
            },
            IMMDeviceEnumerator, IMMNotificationClient, IMMNotificationClient_Impl,
            MMDeviceEnumerator, eCapture, eCommunications, eConsole,
        },
        System::{
            Com::{CLSCTX_ALL, CoCreateInstance},
            Threading::GetCurrentThreadId,
        },
        UI::WindowsAndMessaging::WM_APP,
    },
    core::{PCWSTR, Result, implement},
};

/// Thread message that only wakes the host loop; the work waits in `Wake::dirty`.
const WAKE: u32 = WM_APP + 55;
/// A default recording device may have changed: bind them again.
const REBIND: u32 = 1;
/// The bound device's mute may have changed: read it again.
const MUTE: u32 = 2;

struct Wake {
    dirty: AtomicU32,
    host: u32,
}
impl Wake {
    fn raise(&self, bit: u32) {
        if self.dirty.fetch_or(bit, Ordering::Relaxed) == 0 {
            let _ = crate::native_window::post_wake(self.host, WAKE);
        }
    }
}

#[implement(IMMNotificationClient)]
struct DeviceEvents(Arc<Wake>);
impl IMMNotificationClient_Impl for DeviceEvents_Impl {
    // Only a new default recording device (normal or calls) matters; one that is removed is followed by this event.
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> {
        if flow == eCapture && (role == eConsole || role == eCommunications) {
            self.0.raise(REBIND);
        }
        Ok(())
    }
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

#[implement(IAudioEndpointVolumeCallback)]
struct MuteEvents(Arc<Wake>);
impl IAudioEndpointVolumeCallback_Impl for MuteEvents_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        self.0.raise(MUTE);
        Ok(())
    }
}

/// A bound device's volume, callback and short name; dropping it unregisters, then releases.
struct Endpoint {
    volume: IAudioEndpointVolume,
    events: IAudioEndpointVolumeCallback,
    name: String,
}
impl Drop for Endpoint {
    fn drop(&mut self) {
        // SAFETY: host thread, outside any callback; `events` is the callback registered on it.
        let _ = unsafe { self.volume.UnregisterControlChangeNotify(&self.events) };
    }
}

/// Host-thread owner of the mic's Core Audio objects. Field order is teardown order: the endpoints first.
pub struct Mic {
    endpoints: Vec<Endpoint>,
    devices: Option<(IMMDeviceEnumerator, IMMNotificationClient)>,
    muted: bool,
    wake: Arc<Wake>,
}
impl Drop for Mic {
    fn drop(&mut self) {
        self.endpoints.clear();
        if let Some((enumerator, events)) = &self.devices {
            // SAFETY: host thread; `events` is the client registered on this enumerator.
            let _ = unsafe { enumerator.UnregisterEndpointNotificationCallback(events) };
        }
    }
}
impl Mic {
    /// Subscribes once on the host (STA) thread; the next `refresh` binds the default recording devices. Without
    /// Core Audio there is no mic: nothing shows and a toggle says so.
    pub fn start() -> Self {
        let wake = Arc::new(Wake {
            dirty: AtomicU32::new(REBIND),
            // SAFETY: reads this thread's ID; no pointers.
            host: unsafe { GetCurrentThreadId() },
        });
        let events: IMMNotificationClient = DeviceEvents(Arc::clone(&wake)).into();
        // SAFETY: host STA thread; `events` stays alive in `devices` until it is unregistered.
        let devices = unsafe {
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).and_then(
                |enumerator: IMMDeviceEnumerator| {
                    enumerator.RegisterEndpointNotificationCallback(&events)?;
                    Ok((enumerator, events))
                },
            )
        }
        .inspect_err(|error| eprintln!("Mic: device events: {error}"))
        .ok();
        Self {
            endpoints: Vec::new(),
            devices,
            muted: false,
            wake,
        }
    }
    /// Applies pending callbacks; true when the mute changed. Without any it costs one atomic swap.
    pub fn refresh(&mut self) -> bool {
        let dirty = self.wake.dirty.swap(0, Ordering::Relaxed);
        if dirty == 0 {
            return false;
        }
        if dirty & REBIND != 0 {
            self.endpoints.clear();
            if let Some((enumerator, _)) = &self.devices {
                self.endpoints = bind(enumerator, &self.wake)
                    .inspect_err(|error| eprintln!("Mic: no recording device: {error}"))
                    .unwrap_or_default();
            }
        }
        let before = self.muted;
        // Muted only when every bound mic is, so the dot never claims more than is true.
        self.muted = !self.endpoints.is_empty()
            && self.endpoints.iter().all(|endpoint| {
                // SAFETY: host-thread read on a bound endpoint.
                unsafe { endpoint.volume.GetMute() }.is_ok_and(|m| m.as_bool())
            });
        before != self.muted
    }
    pub fn muted(&self) -> bool {
        self.muted
    }
    /// Mutes or unmutes every default recording device; the callbacks bring the new state to `refresh`. Returns
    /// the pill to show: which mic is muted or on now, or that there is none.
    pub fn toggle(&mut self) -> String {
        let muted = !self.muted;
        let set: Vec<&str> = self
            .endpoints
            .iter()
            .filter(|endpoint| {
                // SAFETY: host-thread write on a bound endpoint; no event context, so the callback wakes as for any change.
                unsafe { endpoint.volume.SetMute(muted, std::ptr::null()) }
                    .inspect_err(|error| eprintln!("Mic: mute: {error}"))
                    .is_ok()
            })
            .map(|endpoint| endpoint.name.as_str())
            .collect();
        toggle_text(muted, &set)
    }
    /// The pill an app starting on a muted mic shows.
    pub fn muted_in_use(&self) -> String {
        match self.names()[..] {
            [name] => format!("{name} mic is muted"),
            _ => "Mics are muted".to_owned(),
        }
    }
    fn names(&self) -> Vec<&str> {
        self.endpoints.iter().map(|e| e.name.as_str()).collect()
    }
}

/// The default console recording device and, when it is another one, the default calls device.
fn bind(enumerator: &IMMDeviceEnumerator, wake: &Arc<Wake>) -> Result<Vec<Endpoint>> {
    let mut endpoints = Vec::new();
    let mut ids = Vec::new();
    for role in [eConsole, eCommunications] {
        // SAFETY: host-thread calls on live interfaces; `events` stays alive in `Endpoint` until it is unregistered.
        unsafe {
            let Ok(device) = enumerator.GetDefaultAudioEndpoint(eCapture, role) else {
                continue;
            };
            let id = crate::audio::endpoint_id(&device)?;
            if ids.contains(&id) {
                continue;
            }
            let events: IAudioEndpointVolumeCallback = MuteEvents(Arc::clone(wake)).into();
            let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            volume.RegisterControlChangeNotify(&events)?;
            let name = crate::audio::endpoint_name(&device).unwrap_or_default();
            endpoints.push(Endpoint {
                volume,
                events,
                name: crate::audio::short_name(&name, true),
            });
            ids.push(id);
        }
    }
    Ok(endpoints)
}

/// The pill a toggle shows: the mics `set` are now `muted` or on; none set means no mic was found.
fn toggle_text(muted: bool, set: &[&str]) -> String {
    let state = if muted { "muted" } else { "on" };
    match set {
        [] => "No microphone found".to_owned(),
        [name] => format!("{name} mic {state}"),
        many => format!("{} mics {state}", many.len()),
    }
}

/// The mic went in use (`Some(true)`) or out of it (`Some(false)`) between two reads of the privacy watch.
pub fn edge(was: bool, is: bool) -> Option<bool> {
    (was != is).then_some(is)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Media::Audio::{eCommunications, eRender};

    #[test]
    fn only_a_new_default_recording_device_of_either_role_rebinds_and_any_mute_change_rereads() {
        let wake = Arc::new(Wake {
            dirty: AtomicU32::new(0),
            host: 0,
        });
        let client: IMMNotificationClient = DeviceEvents(Arc::clone(&wake)).into();
        let callback: IAudioEndpointVolumeCallback = MuteEvents(Arc::clone(&wake)).into();
        let take = || wake.dirty.swap(0, Ordering::Relaxed);
        // SAFETY: our own callback objects, given a null ID and null data.
        unsafe {
            for role in [eConsole, eCommunications] {
                client
                    .OnDefaultDeviceChanged(eRender, role, PCWSTR::null())
                    .unwrap();
                assert_eq!(take(), 0);
                client
                    .OnDefaultDeviceChanged(eCapture, role, PCWSTR::null())
                    .unwrap();
                assert_eq!(take(), REBIND);
            }
            callback.OnNotify(std::ptr::null_mut()).unwrap();
            assert_eq!(take(), MUTE);
        }
    }

    #[test]
    fn the_toggle_pill_names_the_mic_or_counts_two() {
        assert_eq!(
            toggle_text(true, &["Jabra Evolve2 65"]),
            "Jabra Evolve2 65 mic muted"
        );
        assert_eq!(
            toggle_text(false, &["Jabra Evolve2 65"]),
            "Jabra Evolve2 65 mic on"
        );
        assert_eq!(toggle_text(true, &["Jabra", "Webcam"]), "2 mics muted");
        assert_eq!(toggle_text(false, &[]), "No microphone found");
    }

    #[test]
    fn a_muted_start_fires_once_per_start_and_a_stop_fires_once() {
        // Watch reads: idle, in use (three repeat signals), stopped, in use again.
        let reads = [false, true, true, true, false, true];
        let edges: Vec<_> = reads.windows(2).filter_map(|w| edge(w[0], w[1])).collect();
        assert_eq!(edges, [true, false, true]);
    }
}
