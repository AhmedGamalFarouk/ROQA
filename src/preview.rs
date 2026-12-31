//! Dock hover previews. DWM draws live thumbnails without capture or copying; the popup exists
//! only while shown, and the wait is one host deadline.

mod close_button;
mod group;

use crate::{
    dock,
    layout::Bounds,
    native_window::NativeWindow,
    shelf_os::Drops,
    theme::Palette,
    window_model::{Identity, WindowKey, WindowModel},
};
use std::time::{Duration, Instant};
use windows::{
    Win32::{
        Foundation::{E_FAIL, HWND, POINT, RECT},
        Graphics::Dwm::{
            DWM_THUMBNAIL_PROPERTIES, DWM_TNP_RECTDESTINATION, DWM_TNP_VISIBLE,
            DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmUnregisterThumbnail,
            DwmUpdateThumbnailProperties,
        },
        UI::{
            Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent},
            WindowsAndMessaging::{
                GW_HWNDNEXT, GetCursorPos, GetTopWindow, GetWindow, MSG, WindowFromPoint,
            },
        },
    },
    core::{Error, Result},
};

/// How long the pointer rests on a slot before its preview shows.
pub const DELAY: Duration = Duration::from_millis(400);
/// Windows walked in z-order looking for the group's topmost; the rest fall back to the first.
const MAX_Z: usize = 1024;

/// A dock and one of its slots: what the pointer rests on.
pub type Spot = (usize, usize);

/// Hover-delay state: which spot the pointer is on, when its preview is due, whether one is shown.
#[derive(Default)]
pub struct Intent {
    spot: Option<Spot>,
    due: Option<Instant>,
    shown: bool,
    leave_at: Option<Instant>,
    /// The last left press on a dock closed this spot's preview (`press`); its release must not reopen it.
    pressed_shut: bool,
}
impl Intent {
    /// Follows the pointer (`None` is off the dock's slots). A new spot restarts the delay; returns true
    /// when that ends a preview that was shown.
    pub fn point(&mut self, spot: Option<Spot>, now: Instant) -> bool {
        self.point_after(spot, now, DELAY)
    }
    /// `point` with its own delay (a file drag resting on a slot raises its window after `dock::RAISE_DELAY`).
    pub fn point_after(&mut self, spot: Option<Spot>, now: Instant, delay: Duration) -> bool {
        if spot == self.spot {
            return false;
        }
        let ended = self.shown;
        *self = Self {
            spot,
            due: spot.map(|_| now + delay),
            ..Self::default()
        };
        ended
    }
    /// The spot whose wait ended, for as long as the pointer stays on it.
    pub fn rested(&self) -> Option<Spot> {
        self.spot.filter(|_| self.shown)
    }
    /// The same spot comes due again after `delay`.
    pub fn again(&mut self, now: Instant, delay: Duration) {
        self.due = self.spot.map(|_| now + delay);
        self.shown = false;
    }
    /// Keeps a shown preview through the gap, then waits for actual popup leave events.
    pub fn point_preview(&mut self, spot: Option<Spot>, over_popup: bool, now: Instant) -> bool {
        if self.shown && spot.is_none() {
            if over_popup {
                self.leave_at = None;
                return false;
            }
            let due = *self
                .leave_at
                .get_or_insert(now + Duration::from_millis(250));
            if now < due {
                return false;
            }
        } else {
            self.leave_at = None;
        }
        self.point(spot, now)
    }
    pub fn owns(&self, window: HWND) -> bool {
        self.spot.is_some_and(|(hwnd, _)| hwnd == window.0 as usize)
    }
    pub fn spot(&self) -> Option<Spot> {
        self.spot
    }
    /// The spot whose preview is due, once. Ask `dismiss` if showing it fails.
    pub fn take_due(&mut self, now: Instant) -> Option<Spot> {
        self.due.filter(|&due| now >= due)?;
        self.due = None;
        self.shown = true;
        self.spot
    }
    /// A click, a vanished window or a failed show: nothing is shown or pending until the pointer
    /// moves to another spot. Returns whether a preview was shown.
    pub fn dismiss(&mut self) -> bool {
        self.due = None;
        self.leave_at = None;
        self.pressed_shut = false;
        std::mem::take(&mut self.shown)
    }
    /// A left press on a dock: `dismiss`, remembering whether it closed a shown preview for the release.
    pub fn press(&mut self) -> bool {
        self.pressed_shut = self.dismiss();
        self.pressed_shut
    }
    /// A click on an app in front with several windows (`dock::lists_windows`): shows its list now, unless this
    /// click's press just closed it. Returns whether it shows; a closing click stays quiet until re-entry.
    pub fn toggle(&mut self, spot: Spot, now: Instant) -> bool {
        if self.spot == Some(spot) && std::mem::take(&mut self.pressed_shut) {
            return false;
        }
        *self = Self {
            spot: Some(spot),
            due: Some(now),
            ..Self::default()
        };
        true
    }
    pub fn deadline(&self) -> Option<Instant> {
        self.due.into_iter().chain(self.leave_at).min()
    }
}

/// The window to preview: the group's foreground window, else its topmost in `z_order` (window handles,
/// top first: the most recently used), else its first.
fn most_recent(
    group: &[WindowKey],
    foreground: Option<WindowKey>,
    z_order: impl IntoIterator<Item = usize>,
) -> Option<WindowKey> {
    foreground
        .filter(|key| group.contains(key))
        .or_else(|| {
            z_order
                .into_iter()
                .find_map(|handle| group.iter().find(|key| key.handle == handle).copied())
        })
        .or_else(|| group.first().copied())
}

/// The window a group lists first and a click on its background tile brings forward (`most_recent` over the live
/// z-order), so the click and the preview agree.
pub fn first_window(group: &[WindowKey]) -> Option<WindowKey> {
    most_recent(group, dock::listed_foreground(), z_order())
}

/// `first_window` over the windows the preview would list (`valid`), so a window that went away but is still
/// in the catalog never wins the click. Only a group of several windows with none in front needs the z-order
/// walk; every other group's click does not read it.
pub fn background_target(group: &[WindowKey]) -> Option<WindowKey> {
    let foreground = dock::listed_foreground();
    pick_background(group, dock::valid_target, foreground, z_order)
}

fn pick_background<I: IntoIterator<Item = usize>>(
    group: &[WindowKey],
    valid: impl Fn(WindowKey) -> bool,
    foreground: Option<WindowKey>,
    z_order: impl FnOnce() -> I,
) -> Option<WindowKey> {
    if group.len() < 2 || foreground.is_some_and(|key| group.contains(&key)) {
        return None;
    }
    let targets: Vec<_> = group.iter().copied().filter(|&key| valid(key)).collect();
    most_recent(&targets, foreground, z_order())
}

/// Top-level window handles, topmost first, lazily: the walk stops where the caller stops.
fn z_order() -> impl Iterator<Item = usize> {
    // SAFETY: scalar window-order queries on transient foreign HWNDs; a failure ends the walk.
    let top = unsafe { GetTopWindow(None) }.ok();
    std::iter::successors(top, |&window| {
        // SAFETY: as above.
        unsafe { GetWindow(window, GW_HWNDNEXT) }.ok()
    })
    .filter(|window| !window.0.is_null())
    .map(|window| window.0 as usize)
    .take(MAX_Z)
}

#[derive(Clone, Copy)]
pub struct Placement {
    pub owner: HWND,
    pub slot_x: i32,
    pub dock: Bounds,
    pub work: Bounds,
    pub dpi: u32,
}

/// A right-click on a window in a preview, at screen `x`.
pub struct Asked {
    pub window: WindowKey,
    pub title: String,
    pub x: i32,
}

pub struct Popup {
    identity: Identity,
    view: group::Panel,
    palette: Palette,
    at: Placement,
}

impl Popup {
    pub fn show(
        item: &dock::DockItem,
        model: &WindowModel,
        palette: Palette,
        at: Placement,
    ) -> Result<Self> {
        let mut targets: Vec<_> = item
            .windows
            .iter()
            .copied()
            .filter(|&key| dock::valid_target(key))
            .collect();
        let first =
            first_window(&targets).ok_or_else(|| Error::new(E_FAIL, "No window to preview."))?;
        if let Some(index) = targets.iter().position(|&key| key == first) {
            targets[..=index].rotate_right(1);
        }
        let view = group::Panel::show(targets, model, item.executable.as_deref(), palette, at)?;
        Ok(Self {
            identity: item.identity.clone(),
            view,
            palette,
            at,
        })
    }

    /// Follows the app's windows while shown: one that closed or opened fits the panel again, a new title is drawn.
    /// False when nothing is left to show.
    pub fn refresh(&mut self, item: Option<&dock::DockItem>, model: &WindowModel) -> bool {
        let Some(item) =
            item.filter(|item| item.identity == self.identity && item.members.is_empty())
        else {
            return false;
        };
        let live = item.windows.iter().filter(|&&key| dock::valid_target(key));
        if self.view.shows(live) {
            self.view.retitle(model);
            return true;
        }
        let Ok(mut next) = Self::show(item, model, self.palette, self.at) else {
            return false;
        };
        next.view.scroll_to(self.view.offset);
        *self = next;
        true
    }

    pub fn under_pointer(&self) -> bool {
        self.view.under_pointer()
    }

    /// The dock it stands over, when `hwnd` is one of its windows.
    pub fn dock_of(&self, hwnd: HWND) -> Option<HWND> {
        self.view.owns(hwnd).then_some(self.at.owner)
    }

    /// Its windows hear a file drag from now on; they take no drop.
    pub fn hear(&mut self, drops: &Drops) {
        self.view.hear(drops);
    }

    /// A file drag is at this screen point, or has left: the window under it lights up. What it is on, as a `Spot`.
    pub fn drag(&mut self, at: Option<POINT>) -> Option<Spot> {
        self.view.drag(at)
    }

    /// The drag rested on what it is on (`drag`): that window comes forward. True when the list scrolled instead, and
    /// may go on.
    pub fn rest(&mut self) -> bool {
        self.view.rest()
    }

    /// The message of an activation Windows refused since the last call.
    pub fn take_failure(&mut self) -> Option<&'static str> {
        self.view.failure.take()
    }

    /// The window whose menu a right-click asked for since the last call.
    pub fn take_asked(&mut self) -> Option<Asked> {
        self.view.asked.take()
    }

    pub fn message(&mut self, message: &MSG) -> bool {
        self.view.message(message)
    }
}

fn pointed_window() -> HWND {
    let mut point = POINT::default();
    // SAFETY: scalar cursor coordinates and HWND query.
    unsafe {
        if GetCursorPos(&mut point).is_ok() {
            WindowFromPoint(point)
        } else {
            HWND::default()
        }
    }
}

fn track_leave(window: HWND) {
    // SAFETY: one leave notification for our live window.
    let _ = unsafe {
        TrackMouseEvent(&mut TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: window,
            dwHoverTime: 0,
        })
    };
}

struct Thumbnail {
    id: isize,
    window: NativeWindow,
}

impl Thumbnail {
    fn create(owner: HWND, target: WindowKey) -> Result<Self> {
        let window = NativeWindow::create_preview("ROQA App Preview", Some(owner))?;
        // SAFETY: our destination lives until Drop; DWM validates the foreign source HWND.
        let id = unsafe { DwmRegisterThumbnail(window.0, HWND(target.handle as *mut _)) }?;
        Ok(Self { id, window })
    }

    fn size(&self) -> Result<(i32, i32)> {
        // SAFETY: this thumbnail registration is owned by self.
        let size = unsafe { DwmQueryThumbnailSourceSize(self.id) }?;
        Ok((size.cx, size.cy))
    }

    fn place(&self, bounds: Bounds) -> Result<()> {
        self.window.resize(bounds)?;
        let properties = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE,
            rcDestination: RECT {
                left: 0,
                top: 0,
                right: bounds.width,
                bottom: bounds.height,
            },
            fVisible: true.into(),
            ..Default::default()
        };
        // SAFETY: `properties` outlives the call; the id is ours.
        unsafe { DwmUpdateThumbnailProperties(self.id, &properties) }
    }
}
impl Drop for Thumbnail {
    fn drop(&mut self) {
        // SAFETY: releases the id registered in `show`; the window is destroyed after this, by its field.
        unsafe {
            let _ = DwmUnregisterThumbnail(self.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(handle: usize) -> WindowKey {
        WindowKey {
            handle,
            process: handle as u32,
        }
    }

    #[test]
    fn transfer_holds_through_gap_and_popup_then_expires_once() {
        let t0 = Instant::now();
        let mut intent = Intent::default();
        intent.point(Some((1, 2)), t0);
        intent.take_due(t0 + DELAY);
        let leave = t0 + DELAY;
        assert!(!intent.point_preview(None, false, leave));
        assert_eq!(intent.deadline(), Some(leave + Duration::from_millis(250)));
        assert!(!intent.point_preview(None, true, leave + Duration::from_millis(249)));
        assert_eq!(intent.deadline(), None);
        assert!(!intent.point_preview(None, true, leave + Duration::from_secs(10)));
        let leave = leave + Duration::from_secs(11);
        assert!(!intent.point_preview(None, false, leave));
        assert!(intent.point_preview(None, false, leave + Duration::from_millis(250)));
        assert_eq!((intent.spot(), intent.deadline()), (None, None));
        assert!(!intent.point_preview(None, false, leave + Duration::from_secs(1)));
    }

    #[test]
    fn returning_to_icon_or_clicking_cancels_transfer_deadline() {
        let t0 = Instant::now();
        let mut intent = Intent::default();
        intent.point(Some((1, 2)), t0);
        intent.take_due(t0 + DELAY);
        intent.point_preview(None, false, t0 + DELAY);
        assert!(!intent.point_preview(Some((1, 2)), false, t0 + DELAY));
        assert_eq!(intent.deadline(), None);
        intent.point_preview(None, false, t0 + DELAY);
        assert!(intent.dismiss());
        assert_eq!(intent.deadline(), None);
        assert!(!intent.point_preview(Some((1, 2)), false, t0 + DELAY));
        assert_eq!(intent.take_due(t0 + DELAY * 10), None);
    }

    #[test]
    fn transfer_cancels_on_other_slot_and_does_not_delay_unshown_intent() {
        let t0 = Instant::now();
        let mut intent = Intent::default();
        intent.point(Some((1, 2)), t0);
        intent.point_preview(None, false, t0);
        assert_eq!(intent.deadline(), None);
        intent.point(Some((1, 2)), t0);
        intent.take_due(t0 + DELAY);
        intent.point_preview(None, false, t0 + DELAY);
        assert!(intent.point_preview(Some((2, 3)), false, t0 + DELAY));
        assert_eq!(intent.spot(), Some((2, 3)));
        assert_eq!(intent.deadline(), Some(t0 + DELAY * 2));
        assert!(!intent.owns(HWND::default()));
        assert!(intent.owns(HWND(2_usize as *mut _)));
    }

    #[test]
    fn the_preview_waits_400_ms_on_one_slot_and_restarts_on_another() {
        let t0 = Instant::now();
        let at = |ms| t0 + Duration::from_millis(ms);
        let mut intent = Intent::default();
        assert_eq!(
            (intent.deadline(), intent.take_due(at(10_000))),
            (None, None)
        );
        assert!(!intent.point(Some((1, 2)), t0));
        assert_eq!(intent.deadline(), Some(at(400)));
        // Early wakes show nothing; a move within the same slot does not restart the delay.
        assert_eq!(intent.take_due(at(399)), None);
        assert!(!intent.point(Some((1, 2)), at(300)));
        assert_eq!(intent.deadline(), Some(at(400)));
        assert_eq!(intent.take_due(at(400)), Some((1, 2)));
        // Shown once: no deadline, no second show.
        assert_eq!((intent.deadline(), intent.take_due(at(900))), (None, None));
        // Another slot ends the shown preview and starts a new delay from that moment.
        assert!(intent.point(Some((1, 3)), at(1000)));
        assert_eq!(intent.deadline(), Some(at(1400)));
        // Leaving before the delay ends nothing shown and cancels the deadline.
        assert!(!intent.point(None, at(1100)));
        assert_eq!((intent.deadline(), intent.take_due(at(9000))), (None, None));
        // Another dock with the same slot number is a different spot.
        assert!(!intent.point(Some((1, 3)), at(2000)));
        assert!(!intent.point(Some((2, 3)), at(2100)));
        assert_eq!(intent.deadline(), Some(at(2500)));
    }

    #[test]
    fn a_resting_drag_fires_once_after_its_own_delay_and_leaving_cancels_it() {
        let t0 = Instant::now();
        let delay = Duration::from_millis(600);
        let mut intent = Intent::default();
        intent.point_after(Some((1, 2)), t0, delay);
        assert_eq!(intent.deadline(), Some(t0 + delay));
        assert_eq!(intent.take_due(t0 + delay - Duration::from_millis(1)), None);
        assert_eq!(intent.take_due(t0 + delay), Some((1, 2)));
        // The drag keeps resting on that slot: it does not fire again.
        intent.point_after(Some((1, 2)), t0 + delay * 2, delay);
        assert_eq!(
            (intent.deadline(), intent.take_due(t0 + delay * 3)),
            (None, None)
        );
        // A drag that leaves before the delay never fires.
        intent.point_after(Some((1, 3)), t0 + delay * 4, delay);
        intent.point_after(None, t0 + delay * 4 + Duration::from_millis(100), delay);
        assert_eq!(
            (intent.deadline(), intent.take_due(t0 + delay * 9)),
            (None, None)
        );
    }

    #[test]
    fn a_click_or_failure_stays_quiet_until_the_pointer_changes_slot() {
        let t0 = Instant::now();
        let mut intent = Intent::default();
        intent.point(Some((1, 1)), t0);
        assert_eq!(intent.take_due(t0 + DELAY), Some((1, 1)));
        assert!(intent.dismiss(), "a shown preview was dismissed");
        assert!(!intent.dismiss());
        // The pointer keeps moving inside the slot: still nothing.
        assert!(!intent.point(Some((1, 1)), t0 + DELAY * 2));
        assert_eq!(intent.deadline(), None);
        // Leaving and re-entering (or another slot) re-arms it.
        intent.point(None, t0 + DELAY * 3);
        intent.point(Some((1, 1)), t0 + DELAY * 3);
        assert_eq!(intent.deadline(), Some(t0 + DELAY * 4));
        // A dismissal before the show (a pending click) cancels the deadline and reports nothing shown.
        assert!(!intent.dismiss());
        assert_eq!(intent.deadline(), None);
    }

    #[test]
    fn clicks_alternate_the_list_and_a_closing_click_waits_for_reentry() {
        let t0 = Instant::now();
        let at = |ms| t0 + Duration::from_millis(ms);
        let mut intent = Intent::default();
        intent.point(Some((1, 2)), t0);
        // Click 2 (the app is in front): the press closes nothing, the release shows the list now, no 400 ms wait.
        assert!(!intent.press());
        assert!(intent.toggle((1, 2), at(50)));
        assert_eq!(intent.take_due(at(50)), Some((1, 2)));
        assert_eq!(intent.spot(), Some((1, 2)));
        // Click 3: its press closes the list, its release keeps it closed and hover does not reopen it.
        assert!(intent.press());
        assert!(!intent.toggle((1, 2), at(100)));
        assert!(!intent.point(Some((1, 2)), at(200)));
        assert_eq!((intent.deadline(), intent.take_due(at(5000))), (None, None));
        // Click 4 opens it again.
        assert!(!intent.press());
        assert!(intent.toggle((1, 2), at(5100)));
        assert_eq!(intent.take_due(at(5100)), Some((1, 2)));
        // Shown by click, then the pointer leaves the slot without entering the list: the usual 250 ms grace.
        assert!(!intent.point_preview(None, false, at(6000)));
        assert!(intent.point_preview(None, false, at(6250)));
        // Back on the slot: a normal hover, after 400 ms.
        intent.point(Some((1, 2)), at(7000));
        assert_eq!(intent.deadline(), Some(at(7400)));
        // A hover-shown list closes on the in-front click too.
        assert_eq!(intent.take_due(at(7400)), Some((1, 2)));
        assert!(intent.press());
        assert!(!intent.toggle((1, 2), at(7500)));
        // A dismissal that was not this press (a menu, a vanished window) never swallows the next click.
        intent.point(None, at(8000));
        intent.point(Some((1, 2)), at(8000));
        intent.take_due(at(8400));
        intent.dismiss();
        assert!(!intent.press());
        assert!(intent.toggle((1, 2), at(8500)));
        // Another slot's click opens its own list at once.
        assert!(intent.toggle((1, 3), at(9000)));
        assert_eq!(intent.take_due(at(9000)), Some((1, 3)));
    }

    #[test]
    fn the_most_recent_window_is_the_foreground_one_else_the_topmost() {
        let group = [key(10), key(20), key(30)];
        // The foreground member wins over z-order.
        assert_eq!(most_recent(&group, Some(key(30)), [20, 10]), Some(key(30)));
        // A foreground window of another group is ignored; the topmost member in z-order wins.
        assert_eq!(
            most_recent(&group, Some(key(99)), [5, 30, 10]),
            Some(key(30))
        );
        assert_eq!(most_recent(&group, None, [99, 20, 30]), Some(key(20)));
        // Not in the walk at all: the first, and nothing for an empty group.
        assert_eq!(most_recent(&group, None, [99]), Some(key(10)));
        assert_eq!(most_recent(&[], Some(key(10)), [10]), None);
        // The walk is lazy: it stops once a member is found.
        let mut seen = 0;
        let walk = [7, 20, 8, 9].into_iter().inspect(|_| seen += 1);
        assert_eq!(most_recent(&group, None, walk), Some(key(20)));
        assert_eq!(seen, 2);
    }

    #[test]
    fn a_background_click_picks_among_the_windows_the_preview_lists() {
        let group = [key(10), key(20)];
        let walk = || [20, 10];
        // Window 20 is above 10 but gone: the valid member wins, as in the preview.
        assert_eq!(
            pick_background(&group, |k| k.handle != 20, None, walk),
            Some(key(10))
        );
        assert_eq!(pick_background(&group, |_| true, None, walk), Some(key(20)));
        // No lookup (the walk would panic) for an empty group, one window, or a group already in front.
        let never = || -> [usize; 0] { panic!("z-order read") };
        assert_eq!(pick_background(&[], |_| true, None, never), None);
        assert_eq!(pick_background(&[key(10)], |_| true, None, never), None);
        assert_eq!(
            pick_background(&group, |_| true, Some(key(10)), never),
            None
        );
    }
}
