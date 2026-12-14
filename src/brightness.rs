//! Monitor brightness for the left-edge slider: external monitors over DDC/CI (dxva2), a laptop's built-in panel
//! over the video driver's brightness IOCTLs on `\\.\LCD`.
//!
//! The calls take tens to hundreds of milliseconds and may hang on a flaky monitor, so they run on one
//! lazily started worker thread behind a small bounded queue; the host never waits for them. The worker
//! opens the monitor's physical handles for each job and destroys them before the next, so none is held.
//! Only a monitor DisplayConfig calls embedded takes the panel path, so an external screen never moves the panel.
//! A driver that refuses the IOCTLs reports "not supported", as before (WMI is the fallback if that proves common).
use crate::chan::{Receiver, Sender, channel};
use windows::Win32::{
    Devices::Display::{
        DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_HEADER,
        DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED,
        DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
        DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY, DestroyPhysicalMonitors, DisplayConfigGetDeviceInfo,
        GetDisplayConfigBufferSizes, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
        GetPhysicalMonitorsFromHMONITOR, PHYSICAL_MONITOR, QDC_ONLY_ACTIVE_PATHS,
        QueryDisplayConfig, SetMonitorBrightness,
    },
    Foundation::{GENERIC_READ, GENERIC_WRITE, POINT},
    Graphics::Gdi::{HMONITOR, MONITOR_DEFAULTTONULL, MonitorFromPoint},
    UI::WindowsAndMessaging::WM_APP,
};

/// Thread message that only wakes the host loop; results wait in the channel.
const WAKE: u32 = WM_APP + 52;
/// Jobs queued at most; a full queue drops the job (`write` says so, and the caller keeps the value).
const QUEUE: usize = 8;

/// A monitor, found again on the worker by a point inside it (an HMONITOR does not outlive a topology change).
pub type Target = (i32, i32);

enum Job {
    Read(Target),
    Write(Target, u8),
}

/// What the worker found for `target`: its brightness percent, or `None` without DDC/CI.
pub struct Reading {
    pub target: Target,
    pub percent: Option<u8>,
}

/// The host's end: queues jobs and collects readings. Dropping it lets the worker finish and exit; it is
/// not joined, so a hung monitor call never delays shutdown (the process exit reaps the thread).
pub struct Brightness {
    jobs: Sender<Job>,
    readings: Receiver<Reading>,
}
impl Brightness {
    /// Starts the worker; `None` if the thread cannot be created.
    pub fn start(host: u32) -> Option<Self> {
        let (jobs, queue) = channel(QUEUE);
        let (done, readings) = channel(usize::MAX);
        std::thread::Builder::new()
            .name("roqa-brightness".into())
            .spawn(move || work(&queue, &done, host))
            .ok()?;
        Some(Self { jobs, readings })
    }
    /// Asks for the current level; it arrives through `poll`.
    pub fn read(&self, target: Target) {
        let _ = self.jobs.try_send(Job::Read(target));
    }
    /// Asks for a new level, 0 to 100; `false` when the queue was full and nothing was queued.
    pub fn write(&self, target: Target, percent: u8) -> bool {
        self.jobs.try_send(Job::Write(target, percent)).is_ok()
    }
    pub fn poll(&self) -> Option<Reading> {
        self.readings.try_recv().ok()
    }
}

fn work(queue: &Receiver<Job>, done: &Sender<Reading>, host: u32) {
    // The raw (min, max) of each monitor read so far, keyed by its target.
    let mut ranges: Vec<(Target, (u32, u32))> = Vec::new();
    while let Ok(first) = queue.recv() {
        let mut batch = vec![first];
        while let Ok(job) = queue.try_recv() {
            batch.push(job);
        }
        for job in coalesce(batch) {
            match job {
                Job::Read(target) => {
                    let found = read_raw(target);
                    if let Some((_, min, max)) = found {
                        ranges.retain(|(known, _)| *known != target);
                        ranges.push((target, (min, max)));
                    }
                    let percent = found.map(|(current, min, max)| percent_of(current, min, max));
                    if done.send(Reading { target, percent }).is_err() {
                        return; // the host is gone
                    }
                    // A window post, so a message box or menu loop does not drop it (`native_window::post_wake`).
                    let _ = crate::native_window::post_wake(host, WAKE);
                }
                Job::Write(target, percent) => {
                    let range = ranges
                        .iter()
                        .find(|(known, _)| *known == target)
                        .map(|r| r.1);
                    let range = range.or_else(|| read_raw(target).map(|(_, min, max)| (min, max)));
                    if let Some((min, max)) = range {
                        write_raw(target, scale(percent, min, max));
                    }
                }
            }
        }
    }
}

/// Reads keep their place; of the writes to one monitor only the last survives, in the place it arrived.
fn coalesce(batch: Vec<Job>) -> Vec<Job> {
    let last = |index: usize, target: Target| {
        batch[index + 1..]
            .iter()
            .all(|job| !matches!(job, Job::Write(other, _) if *other == target))
    };
    let keep: Vec<bool> = batch
        .iter()
        .enumerate()
        .map(|(index, job)| match job {
            Job::Write(target, _) => last(index, *target),
            Job::Read(_) => true,
        })
        .collect();
    batch
        .into_iter()
        .zip(keep)
        .filter_map(|(job, keep)| keep.then_some(job))
        .collect()
}

/// A raw DDC value as a whole percent of the monitor's range.
fn percent_of(current: u32, min: u32, max: u32) -> u8 {
    if max <= min {
        return 0;
    }
    let part = u64::from(current.clamp(min, max) - min) * 100;
    (part + u64::from(max - min) / 2).div_euclid(u64::from(max - min)) as u8
}

/// A percent as a raw DDC value in `min..=max`.
fn scale(percent: u8, min: u32, max: u32) -> u32 {
    let span = u64::from(max.saturating_sub(min));
    min + ((span * u64::from(percent.min(100)) + 50) / 100) as u32
}

/// Runs `action` on every physical monitor of the display containing `target` (a duplicated output has
/// several), keeps the answers, then releases them all.
fn with_monitor<T>(
    target: Target,
    mut action: impl FnMut(&PHYSICAL_MONITOR) -> Option<T>,
) -> Vec<T> {
    // SAFETY: documented dxva2 calls on a monitor handle looked up just now; the physical monitors are
    // destroyed before returning, and the array outlives `action`.
    unsafe {
        let monitor = MonitorFromPoint(
            POINT {
                x: target.0,
                y: target.1,
            },
            MONITOR_DEFAULTTONULL,
        );
        if monitor.is_invalid() {
            return Vec::new();
        }
        let mut count = 0;
        if GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut count).is_err() || count == 0 {
            return Vec::new();
        }
        let mut physical = vec![PHYSICAL_MONITOR::default(); count as usize];
        if GetPhysicalMonitorsFromHMONITOR(monitor, &mut physical).is_err() {
            return Vec::new();
        }
        let results = physical.iter().filter_map(&mut action).collect();
        if let Err(error) = DestroyPhysicalMonitors(&physical) {
            eprintln!("Brightness: release: {error}");
        }
        results
    }
}

/// `(current, min, max)` raw values: the built-in panel's percent, else the first physical monitor that answers
/// DDC/CI, else `None`.
fn read_raw(target: Target) -> Option<(u32, u32, u32)> {
    if embedded_at(target) {
        return panel_read().map(|level| (u32::from(level), 0, 100));
    }
    with_monitor(target, |monitor| {
        let (mut min, mut current, mut max) = (0, 0, 0);
        // SAFETY: a valid physical-monitor handle and three local outputs.
        let ok = unsafe {
            GetMonitorBrightness(monitor.hPhysicalMonitor, &mut min, &mut current, &mut max)
        };
        (ok != 0 && max > min).then_some((current, min, max))
    })
    .into_iter()
    .next()
}

/// Writes to every physical monitor of the display; logs when none accepted it.
fn write_raw(target: Target, value: u32) {
    if embedded_at(target) {
        if !panel_write(value.min(100) as u8) {
            eprintln!("Brightness: panel write failed");
        }
        return;
    }
    let written = with_monitor(target, |monitor| {
        // SAFETY: a valid physical-monitor handle and a scalar.
        (unsafe { SetMonitorBrightness(monitor.hPhysicalMonitor, value) } != 0).then_some(())
    });
    if written.is_empty() {
        eprintln!("Brightness: write failed");
    }
}

/// The video IOCTLs (`ntddvdeo.h`): supported levels, current levels, set levels.
const QUERY_SUPPORTED: u32 = 0x0023_0494;
const QUERY_LEVEL: u32 = 0x0023_0498;
const SET_LEVEL: u32 = 0x0023_049C;
/// `DISPLAY_BRIGHTNESS.ucDisplayPolicy`: the level applies on mains and on battery.
const POLICY_BOTH: u8 = 3;

/// Whether the monitor at `target` is a built-in panel (a laptop's screen), by its DisplayConfig output technology.
fn embedded_at(target: Target) -> bool {
    // SAFETY: a monitor lookup by point; no pointers.
    let monitor = unsafe {
        MonitorFromPoint(
            POINT {
                x: target.0,
                y: target.1,
            },
            MONITOR_DEFAULTTONULL,
        )
    };
    !monitor.is_invalid() && embedded_sources(monitor)
}

fn embedded_sources(monitor: HMONITOR) -> bool {
    let Ok(info) = crate::native_window::monitor_info(monitor) else {
        return false;
    };
    let device = until_nul(&info.szDevice);
    let (mut path_count, mut mode_count) = (0, 0);
    // SAFETY: documented DisplayConfig calls; both arrays hold the counts passed with them, and each device-name
    // packet states its own size.
    unsafe {
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count)
            .is_err()
        {
            return false;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
        if QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut path_count,
            paths.as_mut_ptr(),
            &mut mode_count,
            modes.as_mut_ptr(),
            None,
        )
        .is_err()
        {
            return false;
        }
        paths.truncate(path_count as usize);
        paths.iter().any(|path| {
            if !embedded(path.targetInfo.outputTechnology) {
                return false;
            }
            let mut name = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                    size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                    adapterId: path.sourceInfo.adapterId,
                    id: path.sourceInfo.id,
                },
                ..Default::default()
            };
            DisplayConfigGetDeviceInfo(&mut name.header) == 0
                && until_nul(&name.viewGdiDeviceName) == device
        })
    }
}

fn embedded(technology: DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY) -> bool {
    [
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED,
    ]
    .contains(&technology)
}

fn until_nul(wide: &[u16]) -> &[u16] {
    &wide[..wide
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(wide.len())]
}

fn open_panel() -> Option<crate::ipc::OwnedHandle> {
    crate::system_os::open_device(r"\\.\LCD", GENERIC_READ.0 | GENERIC_WRITE.0)
}

/// The panel's level, 0 to 100: the mains level on mains power, else the battery level.
fn panel_read() -> Option<u8> {
    let panel = open_panel()?;
    let mut levels = [0u8; 3];
    (crate::system_os::control(panel.0, QUERY_LEVEL, &[], &mut levels)? == 3).then_some(())?;
    let on_battery = crate::power::Raw::read().is_some_and(|raw| raw.ac == 0);
    Some(levels[if on_battery { 2 } else { 1 }].min(100))
}

/// Sets the panel to the supported level nearest `percent`; false when the driver refused.
fn panel_write(percent: u8) -> bool {
    let Some(panel) = open_panel() else {
        return false;
    };
    let mut supported = [0u8; 256];
    let Some(count) = crate::system_os::control(panel.0, QUERY_SUPPORTED, &[], &mut supported)
    else {
        return false;
    };
    let Some(level) = nearest(&supported[..count], percent) else {
        return false;
    };
    crate::system_os::control(panel.0, SET_LEVEL, &[POLICY_BOTH, level, level], &mut []).is_some()
}

/// The supported level closest to `percent` (the lower on a tie); `None` for an empty table.
fn nearest(levels: &[u8], percent: u8) -> Option<u8> {
    levels
        .iter()
        .copied()
        .min_by_key(|&level| (level.abs_diff(percent), level))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ddc_values_map_to_whole_percents_and_back() {
        // The usual 0..=100 range maps to itself; odd ranges round to the nearest percent.
        assert_eq!(
            (
                percent_of(0, 0, 100),
                percent_of(37, 0, 100),
                percent_of(100, 0, 100)
            ),
            (0, 37, 100)
        );
        assert_eq!(percent_of(5, 0, 10), 50);
        assert_eq!(percent_of(15, 10, 20), 50);
        assert_eq!(
            percent_of(999, 0, 100),
            100,
            "an out-of-range reading clamps"
        );
        assert_eq!(percent_of(3, 5, 5), 0, "an empty range is not divided by");
        assert_eq!(
            (scale(0, 10, 20), scale(50, 10, 20), scale(100, 10, 20)),
            (10, 15, 20)
        );
        assert_eq!(scale(200, 0, 255), 255, "a percent above 100 clamps");
        for percent in 0..=100u8 {
            assert_eq!(percent_of(scale(percent, 0, 100), 0, 100), percent);
        }
    }

    #[test]
    fn a_panel_takes_its_nearest_supported_level_and_only_embedded_outputs_route_to_it() {
        let levels = [0, 10, 25, 50, 75, 100];
        assert_eq!(nearest(&levels, 0), Some(0));
        assert_eq!(nearest(&levels, 30), Some(25));
        assert_eq!(nearest(&levels, 63), Some(75));
        assert_eq!(
            nearest(&[10, 20], 15),
            Some(10),
            "a tie takes the lower level"
        );
        assert_eq!(nearest(&[], 50), None);
        assert!(embedded(DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL));
        assert!(embedded(
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED
        ));
        assert!(
            !embedded(DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY(10)),
            "external DisplayPort"
        );
        assert!(!embedded(DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY(5)), "HDMI");
        assert_eq!(until_nul(&[65, 66, 0, 67]), [65, 66]);
    }

    #[test]
    fn a_batch_keeps_reads_and_only_the_last_write_per_monitor() {
        let (a, b) = ((0, 0), (1920, 0));
        let batch = vec![
            Job::Write(a, 10),
            Job::Read(b),
            Job::Write(b, 40),
            Job::Write(a, 20),
            Job::Write(a, 30),
        ];
        let kept: Vec<(char, Target, u8)> = coalesce(batch)
            .into_iter()
            .map(|job| match job {
                Job::Read(target) => ('r', target, 0),
                Job::Write(target, percent) => ('w', target, percent),
            })
            .collect();
        assert_eq!(kept, [('r', b, 0), ('w', b, 40), ('w', a, 30)]);
        assert!(coalesce(Vec::new()).is_empty());
    }
}
