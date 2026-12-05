//! The system capsule (`cook/design/sohrus-extras.md` item 2): CPU, RAM and network beside the clock in the plain
//! closed pill. It reads every `STEP` through the host's own deadline, only while the capsule is drawn; the reads
//! are well under a millisecond, so they run on the host thread (no worker). Off, hidden, open, a media pill, a
//! notice or the full-screen strip: no reads, no deadline, no state.

use crate::motion::{self, Tween};
use std::time::{Duration, Instant};
use windows::Win32::NetworkManagement::{
    IpHelper::{FreeMibTable, GetIfEntry2, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2},
    Ndis::IfOperStatusUp,
};

pub const STEP: Duration = Duration::from_secs(2);
/// The physical-adapter list is read on show and this often; each reading asks only the cached adapters.
const ADAPTERS_EVERY: Duration = Duration::from_secs(60);
/// A pair further apart than this spans a suspend: it is dropped, never averaged.
const STALE: Duration = Duration::from_secs(6);
const DASH: &str = "\u{2013}";

/// One reading of the raw counters.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Reading {
    at: Instant,
    /// Idle and total processor time (100 ns units).
    cpu: Option<(u64, u64)>,
    /// Bytes received and sent by the connected physical adapters; none when a read failed.
    net: Option<(u64, u64)>,
    /// A physical adapter is connected.
    online: bool,
}

/// The capsule's text: the left wing (`cpu`, `ram`) and the right one (`down`, `up`, `unit`, or `Offline`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub cpu: String,
    pub ram: String,
    pub down: String,
    pub up: String,
    pub unit: &'static str,
    pub offline: bool,
}

/// The capsule: its widening (with the switch, `settle`) and, only while drawn, its readings.
pub struct Sysbar {
    /// The plain pill's growth to the capsule's width, 0 to 1.
    pub fx: Tween,
    live: Live,
}

#[derive(Default)]
struct Live {
    last: Option<Reading>,
    /// The connected physical adapters' LUIDs, and when they were listed.
    adapters: Vec<u64>,
    listed: Option<Instant>,
    due: Option<Instant>,
    pub view: View,
}

impl Sysbar {
    pub fn new(on: bool) -> Self {
        Self {
            fx: Tween::rest(if on { 1.0 } else { 0.0 }),
            live: Live::default(),
        }
    }
    /// The switch: the pill widens or narrows once. True when that starts.
    pub fn switch(&mut self, on: bool) -> bool {
        let to = if on { 1.0 } else { 0.0 };
        let starts = self.fx.target() != to;
        self.fx.retarget(to, motion::SETTLE_TIME, motion::SETTLE);
        starts
    }
    /// The capsule shows (`drawn`) or not: reads when due and returns true when the shown text changed. Not drawn,
    /// it forgets every reading, so the next show starts with a fresh first one.
    pub fn tick(&mut self, drawn: bool, bits: bool, now: Instant) -> bool {
        if !drawn {
            self.live = Live::default();
            return false;
        }
        self.live.tick(bits, now)
    }
    pub fn due(&self) -> Option<Instant> {
        self.live.due
    }
    /// The readings to draw; none while the capsule is not drawn.
    pub fn view(&self) -> Option<&View> {
        self.live.due.map(|_| &self.live.view)
    }
}

impl Live {
    fn tick(&mut self, bits: bool, now: Instant) -> bool {
        if self.due.is_some_and(|due| now < due) {
            return false;
        }
        if self
            .listed
            .is_none_or(|at| now.saturating_duration_since(at) >= ADAPTERS_EVERY)
        {
            self.adapters = adapters();
            self.listed = Some(now);
        }
        let next = Reading {
            at: now,
            cpu: cpu_times(),
            net: net_bytes(&self.adapters),
            online: !self.adapters.is_empty(),
        };
        let ram = crate::widgets::memory().map(|usage| usage.percent);
        let view = view_of(self.last.as_ref(), &next, ram, bits);
        self.last = Some(next);
        self.due = Some(now + STEP);
        let changed = view != self.view;
        self.view = view;
        changed
    }
}

/// The text for `next` after `last` (none on the first reading): rates need two readings, a counter that went
/// back (a reset) or a pair across a suspend shows a dash, never a fake zero.
fn view_of(last: Option<&Reading>, next: &Reading, ram: Option<u32>, bits: bool) -> View {
    let pair = last.filter(|last| next.at.saturating_duration_since(last.at) <= STALE);
    let percent = |value: Option<u32>| value.map_or_else(|| DASH.to_owned(), |v| format!("{v}%"));
    let cpu = pair.and_then(|last| last.cpu.zip(next.cpu)).and_then(
        |((idle0, total0), (idle1, total1))| {
            let total = total1.checked_sub(total0).filter(|total| *total > 0)?;
            let idle = idle1.checked_sub(idle0)?;
            Some((total.saturating_sub(idle) * 100 / total).min(100) as u32)
        },
    );
    let seconds = pair.map_or(0.0, |last| {
        next.at.saturating_duration_since(last.at).as_secs_f64()
    });
    let rates = pair
        .and_then(|last| last.net.zip(next.net))
        .filter(|_| seconds > 0.0)
        .and_then(|((down0, up0), (down1, up1))| {
            let rate = |from: u64, to: u64| Some((to.checked_sub(from)? as f64 / seconds) as u64);
            Some((rate(down0, down1)?, rate(up0, up1)?))
        });
    let (down, up, unit) = match rates {
        Some((down, up)) => rate_pair(down, up, bits),
        None => (DASH.to_owned(), DASH.to_owned(), rate_pair(0, 0, bits).2),
    };
    View {
        cpu: percent(cpu),
        ram: percent(ram),
        down,
        up,
        unit,
        offline: !next.online,
    }
}

/// Two speeds in one unit, chosen by the larger: "2.4", "0.3", "MB/s" (the Network speed setting's bytes or bits).
fn rate_pair(down: u64, up: u64, bits: bool) -> (String, String, &'static str) {
    let (scale, step) = if bits {
        (8.0 / 1000.0, 1000.0)
    } else {
        (1.0 / 1024.0, 1024.0)
    };
    let top = down.max(up) as f64 * scale;
    let (divide, unit) = match (top < 1000.0, top < 1000.0 * step, bits) {
        (true, _, false) => (1.0, "KB/s"),
        (true, _, true) => (1.0, "Kb/s"),
        (false, true, false) => (step, "MB/s"),
        (false, true, true) => (step, "Mb/s"),
        (false, false, false) => (step * step, "GB/s"),
        (false, false, true) => (step * step, "Gb/s"),
    };
    let text = |bytes: u64| {
        let value = bytes as f64 * scale / divide;
        if divide == 1.0 {
            format!("{value:.0}")
        } else {
            format!("{value:.1}")
        }
    };
    (text(down), text(up), unit)
}

/// The widest text each wing can show, measured once for the capsule's fixed width.
pub const WIDEST: [&str; 2] = ["CPU 100%  RAM 100%", "\u{2193}999.9 \u{2191}999.9 MB/s"];

fn cpu_times() -> Option<(u64, u64)> {
    use windows::Win32::{Foundation::FILETIME, System::Threading::GetSystemTimes};
    let (mut idle, mut kernel, mut user) = Default::default();
    // SAFETY: three live out values.
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
    let ticks = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
    // Kernel time includes the idle time.
    Some((ticks(idle), ticks(kernel) + ticks(user)))
}

/// Physical (hardware, not a filter layer) adapters, the `widgets` tile's filter, that are connected.
fn physical_up(row: &MIB_IF_ROW2) -> bool {
    row.InterfaceAndOperStatusFlags._bitfield & 0b11 == 0b01 && row.OperStatus == IfOperStatusUp
}

/// The connected physical adapters (`GetIfTable2`, the slow call: on show and every minute).
fn adapters() -> Vec<u64> {
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    // SAFETY: the API allocates the table; it is read only while alive and freed once below.
    unsafe {
        if GetIfTable2(&mut table).is_err() {
            return Vec::new();
        }
        let rows =
            std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        let found = rows
            .iter()
            .filter(|row| physical_up(row))
            .map(|row| row.InterfaceLuid.Value)
            .collect();
        FreeMibTable(table.cast());
        found
    }
}

/// Bytes in and out of the cached adapters still connected; none when a read failed.
fn net_bytes(adapters: &[u64]) -> Option<(u64, u64)> {
    adapters.iter().try_fold((0u64, 0u64), |(down, up), luid| {
        let mut row = MIB_IF_ROW2::default();
        row.InterfaceLuid.Value = *luid;
        // SAFETY: a live row with its LUID set, as the call requires.
        unsafe { GetIfEntry2(&mut row) }.ok().ok()?;
        Some(if physical_up(&row) {
            (down + row.InOctets, up + row.OutOctets)
        } else {
            (down, up)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(at: Instant, cpu: (u64, u64), net: (u64, u64)) -> Reading {
        Reading {
            at,
            cpu: Some(cpu),
            net: Some(net),
            online: true,
        }
    }

    #[test]
    fn the_first_reading_shows_ram_and_dashes_never_a_zero() {
        let now = Instant::now();
        let view = view_of(None, &reading(now, (0, 0), (0, 0)), Some(42), false);
        assert_eq!(
            (
                view.cpu.as_str(),
                view.ram.as_str(),
                view.down.as_str(),
                view.up.as_str()
            ),
            (DASH, "42%", DASH, DASH)
        );
        assert_eq!(view.unit, "KB/s");
        assert_eq!(
            view_of(None, &reading(now, (0, 0), (0, 0)), None, false).ram,
            DASH
        );
    }

    #[test]
    fn rates_need_two_readings_and_a_reset_or_suspend_drops_the_pair() {
        let t0 = Instant::now();
        let a = reading(t0, (100, 1000), (1_000_000, 50_000));
        let b = reading(
            t0 + STEP,
            (180, 1400),
            (1_000_000 + 2 * 2_516_582, 50_000 + 2 * 314_573),
        );
        let view = view_of(Some(&a), &b, Some(42), false);
        // 400 total, 80 idle: 80 % busy. 2.4 MB/s down and 0.3 MB/s up.
        assert_eq!(
            (
                view.cpu.as_str(),
                view.down.as_str(),
                view.up.as_str(),
                view.unit
            ),
            ("80%", "2.4", "0.3", "MB/s")
        );
        assert_eq!(view_of(Some(&a), &b, Some(42), true).unit, "Mb/s");
        // A counter that went back is a reset: dashes, not zero.
        let reset = reading(t0 + STEP, (180, 1400), (10, 50_100));
        let view = view_of(Some(&a), &reset, Some(42), false);
        assert_eq!((view.down.as_str(), view.cpu.as_str()), (DASH, "80%"));
        // Across a suspend the pair is dropped.
        let late = reading(
            t0 + Duration::from_secs(600),
            (180, 1400),
            (2_000_000, 60_000),
        );
        assert_eq!(view_of(Some(&a), &late, Some(42), false).cpu, DASH);
        let offline = Reading { online: false, ..b };
        assert!(view_of(Some(&a), &offline, Some(42), false).offline);
    }

    #[test]
    fn units_follow_the_larger_rate() {
        assert_eq!(
            rate_pair(120 * 1024, 12 * 1024, false),
            ("120".into(), "12".into(), "KB/s")
        );
        assert_eq!(
            rate_pair(5 * 1024 * 1024, 0, false),
            ("5.0".into(), "0.0".into(), "MB/s")
        );
        assert_eq!(rate_pair(2_000_000_000, 0, false).2, "GB/s");
        assert_eq!(
            rate_pair(125_000, 0, true),
            ("1.0".into(), "0.0".into(), "Mb/s")
        );
    }

    #[test]
    fn off_or_hidden_forgets_everything_and_has_no_deadline() {
        let mut bar = Sysbar::new(false);
        let now = Instant::now();
        assert!(bar.tick(true, false, now), "the first reading draws");
        assert_eq!(bar.due(), Some(now + STEP));
        assert!(bar.view().is_some());
        assert!(
            !bar.tick(true, false, now + Duration::from_millis(500)),
            "not due yet"
        );
        assert!(!bar.tick(false, false, now));
        assert_eq!((bar.due(), bar.live.last, bar.view()), (None, None, None));
        assert!(
            bar.switch(true) && !bar.switch(true),
            "the pill widens once"
        );
    }
}
