//! Anchored interaction ownership, dismissal and surface visibility, and the notch's keys mode.
use super::*;
use crate::notch_keys::{self, Focus, Key, Step};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RETURN,
    VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};

/// The click-through key fades the dock and notch by this much, over `motion::SETTLE_TIME`.
pub(super) const CLICK_THROUGH_FADE: f32 = 0.45;

/// A dock lost its pointer (capture taken away, or the pointer left with the button up elsewhere): its press and
/// drag end with no click and no write, so a later release cannot complete them. `unless_captured` keeps them
/// while the dock still holds the capture (a leave during a drag).
pub(super) fn cancel_dock_gesture(
    drag: &mut Option<Drag>,
    press: &mut Option<dock::Press>,
    dock: HWND,
    unless_captured: bool,
) {
    // SAFETY: scalar capture query on this thread.
    if unless_captured && unsafe { GetCapture() } == dock {
        return;
    }
    let window = dock.0 as usize;
    if drag.as_ref().is_some_and(|d| d.origin.window() == window) {
        take_drag(drag);
    }
    if press.as_ref().is_some_and(|p| p.window() == window) {
        *press = None;
    }
}

impl Desktop {
    /// Opens a shell interaction with an explicit origin before injecting its opening input.
    pub(super) fn open_flyout(&mut self, hwnd: HWND, kind: crate::anchored::Kind) {
        if self
            .native_popup
            .close_shown(crate::anchored::Owner(hwnd), kind)
        {
            return;
        }
        let Some(surface) = self
            .surfaces
            .iter()
            .find(|s| s.window.0 == hwnd && s.visible)
        else {
            return;
        };
        let Some(work) = self
            .monitors
            .iter()
            .find(|m| m.device == surface.monitor)
            .map(|m| m.work)
        else {
            return;
        };
        let button = if kind == crate::anchored::Kind::Tray {
            Button::Tray
        } else {
            Button::Start
        };
        let (left, width) = dock::span(
            surface.dock_buttons,
            surface.bounds.width,
            surface.dpi,
            Hit::Button(button),
        );
        let anchor = (
            surface.bounds.x + left + width / 2,
            surface.bounds.y - dock::px(8, surface.dpi),
        );
        if !self
            .native_popup
            .open(crate::anchored::Owner(hwnd), kind, anchor, work)
        {
            eprintln!("Shell popup: another interaction is open or Windows refused input");
        }
    }
    /// Left button released on a dock. Returns true when it ended a reorder drag (so it is not a click):
    /// the pin moves to the slot under the pointer, as one store change. A drag whose dock or app no longer
    /// holds its slot (a refresh moved the list) writes nothing.
    pub(super) fn end_drag(&mut self, hwnd: HWND, lparam: LPARAM) -> bool {
        let Some(drag) = take_drag(&mut self.drag) else {
            return false;
        };
        if !drag.active {
            return false;
        }
        let slots = self.dock_slots();
        // The lifted icon and the gap go (a drop that changes nothing still needs this repaint).
        let origin = HWND(drag.origin.window() as *mut _);
        if let Some(dock) = self.surfaces.iter_mut().find(|s| s.window.0 == origin) {
            dock.live = true;
        }
        if !drag.holds(hwnd, &self.dock_items) {
            return true;
        }
        // Released off the app lane there is no drop: nothing is written.
        let drop = self
            .dock_at(hwnd)
            .and_then(|dock| dock.drop_at(point(lparam), self.dock_items.len(), slots));
        let (slot, group) = match dock::classify_drop(drop, drag.from, &self.dock_items, &self.pins)
        {
            Some(dock::DropKind::Reorder(slot)) => (slot, false),
            Some(dock::DropKind::Group(slot)) => (slot, true),
            Some(dock::DropKind::Full) => {
                self.say_pins_full(true);
                return true;
            }
            Some(dock::DropKind::Refused) | None => return true,
        };
        let key = |item: &dock::DockItem| {
            dock::pinned_as(item, &self.pins).unwrap_or_else(|| item.identity.clone())
        };
        let (target, source) = (
            key(&self.dock_items[slot]),
            key(&self.dock_items[drag.from]),
        );
        let mut full = false;
        self.change_pins(|pins| {
            if group {
                return pins.group(&source, &target);
            }
            // A running app that is not pinned pins where it is dropped (never on its own slot).
            let added = pins.position(&source).is_none();
            if added && (slot == drag.from || !menus::add_pin(pins, source.clone(), &mut full)) {
                return false;
            }
            let moved = pins
                .position(&source)
                .zip(
                    pins.position(&target)
                        .or_else(|| pins.items().len().checked_sub(1)),
                )
                .is_some_and(|(from, to)| pins.move_to(from, to));
            added || moved
        });
        self.say_pins_full(full);
        true
    }
    /// The same ownership snapshot governs tuck, notch dismissal and visibility.
    pub(super) fn interaction_owners(&self) -> [Option<HWND>; 8] {
        [
            self.menu.as_ref().map(|m| m.dock()),
            self.hover_popup.as_ref().map(|m| m.dock()),
            self.group_strip.as_ref().map(|strip| strip.dock),
            self.popup.as_ref().and_then(|_| {
                self.surfaces
                    .iter()
                    .find(|s| self.preview.owns(s.window.0))
                    .map(|s| s.window.0)
            }),
            self.native_popup.owner().map(|owner| owner.0),
            self.pending_popup.map(|(owner, _)| owner.0),
            self.snip.as_ref().and_then(|snip| snip.owner),
            self.notch_keys.as_ref().map(|keys| keys.notch),
        ]
    }
    /// The click-through key: raw key input is read only while the switch is on and something shows; while the
    /// key is held every surface passes clicks and fades, and drops hover as if the pointer had left.
    fn refresh_click_through(&mut self) {
        let watch = self.settings.click_through && self.surfaces.iter().any(|s| s.visible);
        crate::click_key::watch(watch, self.wake.0);
        let held = watch && crate::click_key::held();
        if held != self.through {
            self.through = held;
            self.through_fx
                .retarget(f32::from(held), motion::SETTLE_TIME, motion::SETTLE);
            if held {
                let now = Instant::now();
                for surface in &mut self.surfaces {
                    let tuck = match surface.kind() {
                        SurfaceKind::Dock => &mut self.tuck,
                        SurfaceKind::Notch => &mut self.tuck_notch,
                    };
                    tuck.release(&surface.monitor, now);
                    surface.leave();
                }
            }
        }
        // Also reaches a surface made while the key is held (a rebuild), and every one when it lets go.
        if held || self.through_fx.running(Instant::now()) {
            for surface in &self.surfaces {
                crate::click_key::pass_clicks(surface.window.0, held);
            }
        }
    }
    /// One pass of what draws over the surfaces: the screen-text picker, and the click-through fade, where the whole
    /// canvas of each surface (and a notch's shadow) follows `through_fx`; true while either runs.
    pub(super) fn refresh_overlays(&mut self, now: Instant) -> Result<bool> {
        self.refresh_click_through();
        let picking = self.refresh_screen_text(now)?;
        let opacity = 1.0 - CLICK_THROUGH_FADE * self.through_fx.value(now);
        for surface in &self.surfaces {
            surface.canvas.set_opacity(opacity)?;
            if let Role::Notch { shadow, .. } = &surface.role {
                shadow.canvas.set_opacity(opacity)?;
            }
        }
        Ok(picking || self.through_fx.running(now))
    }
    pub(super) fn refresh_interactions(&mut self) -> u32 {
        let now = Instant::now();
        let native = self.native_popup.refresh(now);
        if self.pending_popup.is_some_and(|(_, due)| now >= due) {
            self.pending_popup = None;
        }
        if self.native_popup.owner().is_some_and(|owner| {
            !self
                .surfaces
                .iter()
                .any(|s| s.window.0 == owner.0 && s.visible)
        }) {
            self.native_popup.cancel();
        }
        native
            .into_iter()
            .chain(self.pending_popup.map(|(_, due)| due))
            .min()
            .map_or(INFINITE, |due| milliseconds_until(due, now))
    }
    /// Dock auto-hide: re-reads which window covers a dock when the catalog or the foreground window's frame
    /// changed, and applies the strips' hover deadlines.
    pub(super) fn refresh_tuck(&mut self, generation: u64) -> Result<()> {
        let now = Instant::now();
        let mut changed = false;
        if self.tuck_generation != Some(generation) {
            self.tuck_generation = Some(generation);
            let frame = dock::foreground_key()
                .filter(|key| dock::valid_target(*key))
                .and_then(|key| {
                    native_window::window_frame(key).map(|(device, frame)| (key, device, frame))
                });
            // No strip on a monitor a full-screen app owns: it would sit over the player's controls.
            let monitors: Vec<_> = self
                .monitors
                .iter()
                .filter(|m| {
                    !self
                        .fullscreen
                        .iter()
                        .any(|(_, device)| device == &m.device)
                })
                .cloned()
                .collect();
            let docks: Vec<_> = self
                .surfaces
                .iter()
                .filter(|s| s.kind() == SurfaceKind::Dock)
                .map(|s| (s.monitor.clone(), s.bounds))
                .collect();
            self.tuck.set_drops(&self.drops);
            self.tuck_notch.set_drops(&self.drops);
            self.tuck
                .set_delays(self.settings.reveal_delay, self.settings.hide_delay);
            self.tuck_notch
                .set_delays(self.settings.reveal_delay, self.settings.hide_delay);
            changed |= self.tuck.sync(
                self.settings.dock_hide,
                frame.clone(),
                &docks,
                &monitors,
                native_window::window_frame,
            );
            // The notch's footprint is its closed pill at the top centre, not the whole transparent window.
            let notches: Vec<_> = self
                .surfaces
                .iter()
                .filter(|s| s.kind() == SurfaceKind::Notch)
                .map(|s| {
                    let width = dock::px(layout::NOTCH.width as i32, s.dpi).min(s.bounds.width);
                    let pill = Bounds {
                        x: s.bounds.x + (s.bounds.width - width) / 2,
                        width,
                        height: dock::px(layout::NOTCH.height as i32, s.dpi),
                        ..s.bounds
                    };
                    (s.monitor.clone(), pill)
                })
                .collect();
            changed |= self.tuck_notch.sync(
                self.settings.notch_hide,
                frame,
                &notches,
                &monitors,
                native_window::window_frame,
            );
        }
        let (surfaces, mascot) = (&self.surfaces, &self.mascot);
        let owners = self.interaction_owners();
        let notice = self.power.extra().footer();
        let popup = |s: &Surface| owners.contains(&Some(s.window.0));
        changed |= self.tuck_notch.tick(now, |device| {
            surfaces.iter().any(|s| {
                s.kind() == SurfaceKind::Notch
                    && s.monitor == device
                    && (s.hovered
                        || s.motion.target() > 0.0
                        || (notice && s.visible)
                        || popup(s)
                        || mascot.keeps(s))
            })
        });
        changed |= self.tuck.tick(now, |device| {
            surfaces.iter().any(|s| {
                s.kind() == SurfaceKind::Dock
                    && s.monitor == device
                    && (s.hovered || popup(s) || mascot.keeps(s))
            })
        });
        if changed {
            self.apply_visibility()?;
        }
        Ok(())
    }
    /// A file drag reached a tucked surface's edge strip: the surface shows for a while.
    pub(super) fn drag_at_edge(&mut self, hwnd: HWND) {
        let now = Instant::now();
        if self.tuck.edge(hwnd, now, super::SHOW_COMMAND)
            || self.tuck_notch.edge(hwnd, now, super::SHOW_COMMAND)
        {
            let _ = self.apply_visibility();
        }
    }
    pub(super) fn tuck_wait(&self) -> u32 {
        self.tuck
            .deadline()
            .into_iter()
            .chain(self.tuck_notch.deadline())
            .min()
            .map_or(INFINITE, |due| milliseconds_until(due, Instant::now()))
    }
    /// returns the wait until the next of those (`INFINITE` with none, the common case).
    #[inline(never)]
    pub(super) fn refresh_close(&mut self) -> u32 {
        let now = Instant::now();
        let owners = self.interaction_owners();
        if self.peek.is_some_and(|due| now >= due) {
            self.peek = None;
            self.surfaces
                .iter_mut()
                .filter(|s| !owners.contains(&Some(s.window.0)))
                .for_each(Surface::close_alert);
        }
        let mut next = self.peek;
        let reveal = dock_tuck::REVEAL[usize::from(self.settings.reveal_delay)];
        let leave = dock_tuck::LEAVE[usize::from(self.settings.hide_delay)];
        let media = self.pages.track(&self.media).is_some();
        for surface in &mut self.surfaces {
            let held = owners.contains(&Some(surface.window.0)) || self.mascot.keeps(surface);
            // A menu or popup this notch held open just closed. Its hover was forced off meanwhile and a closing
            // popup sends no move, so read the real pointer: on the notch it stays open, elsewhere the grace runs.
            if matches!(&surface.role, Role::Notch { linger, engaged: false, .. } if linger.released(held))
                && surface.motion.target() > 0.0
                && surface.pointer_on_notch(media)
            {
                let _ = surface.track_pointer();
                surface.set_notch_hover(true);
            }
            let closed = surface.motion.target() <= 0.0;
            let Role::Notch {
                linger,
                engaged,
                slim,
                slim_since,
                ..
            } = &mut surface.role
            else {
                continue;
            };
            // The full-screen strip: rested on, it grows into the pill and the usual hover intent starts; left
            // (and the panel closed), it shrinks back.
            match slim_since.map(|since| strip_step(since, *engaged, closed, now, (reveal, leave)))
            {
                Some(StripStep::Wait(due)) => {
                    next = Some(next.map_or(due, |soonest: Instant| soonest.min(due)));
                }
                Some(StripStep::Grow) => {
                    *slim_since = None;
                    slim.retarget(0.0, motion::POP_TIME, motion::POP);
                    *engaged = false;
                    surface.set_notch_hover(true);
                    surface.live = true;
                    continue;
                }
                Some(StripStep::Shrink) => {
                    *slim_since = None;
                    slim.retarget(1.0, motion::SETTLE_TIME, motion::SETTLE);
                    surface.live = true;
                }
                Some(StripStep::Hold) | None => {}
            }
            match linger.refresh(now, held, !*engaged && surface.motion.target() > 0.0) {
                Some(due) if now >= due => {
                    linger.clear();
                    surface
                        .motion
                        .retarget(0.0, motion::CLOSE_TIME, motion::CLOSE);
                    surface.live = true;
                }
                Some(due) => next = Some(next.map_or(due, |soonest: Instant| soonest.min(due))),
                None => {}
            }
        }
        next.map_or(INFINITE, |due| milliseconds_until(due, now))
    }
}

impl Surface {
    /// The real pointer is on this notch's shape now, unoccluded.
    fn pointer_on_notch(&self, media: bool) -> bool {
        let mut at = POINT::default();
        let mut bounds = Default::default();
        // SAFETY: local output buffers and this surface's live HWND; no input is synthesized.
        let found = unsafe {
            GetCursorPos(&mut at).is_ok()
                && WindowFromPoint(at) == self.window.0
                && GetWindowRect(self.window.0, &mut bounds).is_ok()
        };
        if !found || self.notice_limits_glance() {
            return false;
        }
        let now = Instant::now();
        layout::set_slim(self.slim(now));
        let (x, y) = (at.x - bounds.left, at.y - bounds.top);
        layout::notch_hit(
            self.bounds.width,
            self.dpi,
            self.motion.value(now),
            media,
            x,
            y,
        )
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum StripStep {
    Wait(Instant),
    /// The pointer rested on the strip for the reveal delay: it grows into the pill.
    Grow,
    /// The pointer left the pill the hide delay ago and the panel is closed: it shrinks back to the strip.
    Shrink,
    /// Due, but the panel is still open: shrink once it closes.
    Hold,
}
/// The full-screen strip's step at `now`, `since` the pointer rested on it (`engaged`) or left it; `delays` are
/// the reveal and hide delays.
pub(super) fn strip_step(
    since: Instant,
    engaged: bool,
    closed: bool,
    now: Instant,
    (reveal, leave): (Duration, Duration),
) -> StripStep {
    let due = since + if engaged { reveal } else { leave };
    match (now >= due, engaged) {
        (false, _) => StripStep::Wait(due),
        (true, true) => StripStep::Grow,
        (true, false) if closed => StripStep::Shrink,
        (true, false) => StripStep::Hold,
    }
}

/// A notch's leave grace can be suspended by its anchored interaction without a timer wake.
#[derive(Default)]
pub(super) struct Linger {
    due: Option<Instant>,
    held: bool,
}
impl Linger {
    pub(super) fn waiting(&self) -> bool {
        self.held || self.due.is_some()
    }
    pub(super) fn clear(&mut self) {
        self.due = None;
    }
    /// The interaction that held this notch has just ended (true until the next `refresh`).
    pub(super) fn released(&self, held: bool) -> bool {
        self.held && !held
    }
    pub(super) fn leave(&mut self, now: Instant) {
        self.due = Some(now + motion::time(motion::LINGER_TIME));
    }
    fn refresh(&mut self, now: Instant, held: bool, unattended: bool) -> Option<Instant> {
        if held {
            self.clear();
        } else if self.held && unattended {
            self.leave(now);
        }
        self.held = held;
        self.due
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_focus_keeps_its_tab_lit_when_the_page_changes() {
        let body = Ring::Body(Bounds {
            x: 0,
            y: 0,
            width: 10,
            height: 10,
        });
        assert_eq!(Ring::open_cell(Some(Ring::Rail(2)), None), Some(2));
        assert_eq!(Ring::open_cell(Some(body), Some(1)), None);
        assert_eq!(Ring::open_cell(None, Some(1)), Some(1));
    }

    #[test]
    fn only_a_real_pointer_move_hides_the_ring() {
        let mut last = POINT { x: 10, y: 20 };
        // Windows repeats a move at the same spot when a window repaints under a resting pointer.
        assert!(!pointer_moved(&mut last, POINT { x: 10, y: 20 }));
        assert!(pointer_moved(&mut last, POINT { x: 11, y: 20 }));
        assert!(!pointer_moved(&mut last, POINT { x: 11, y: 20 }));
    }

    #[test]
    fn the_strip_grows_only_after_the_reveal_delay_and_shrinks_once_closed() {
        let (now, ms) = (Instant::now(), Duration::from_millis);
        let delays = (ms(90), ms(400));
        // A sweep shorter than the reveal delay only waits (and its leave clears the wait).
        assert_eq!(
            strip_step(now, true, true, now + ms(50), delays),
            StripStep::Wait(now + ms(90))
        );
        assert_eq!(
            strip_step(now, true, true, now + ms(90), delays),
            StripStep::Grow
        );
        assert_eq!(
            strip_step(now, false, true, now + ms(100), delays),
            StripStep::Wait(now + ms(400))
        );
        assert_eq!(
            strip_step(now, false, false, now + ms(400), delays),
            StripStep::Hold
        );
        assert_eq!(
            strip_step(now, false, true, now + ms(400), delays),
            StripStep::Shrink
        );
    }
    #[test]
    fn notch_menu_suspends_leave_and_resumes_only_after_its_owner_releases() {
        let now = Instant::now();
        let mut linger = Linger::default();
        linger.leave(now);
        assert_eq!(linger.refresh(now, true, true), None);
        let later = now + std::time::Duration::from_secs(60);
        assert_eq!(linger.refresh(later, true, true), None);
        let due = later + motion::time(motion::LINGER_TIME);
        assert_eq!(linger.refresh(later, false, true), Some(due));
        assert_eq!(linger.refresh(due, false, true), Some(due));
        linger.clear();
        assert_eq!(linger.refresh(due, false, true), None);
    }
    #[test]
    fn a_closing_menu_is_seen_once_so_hover_can_be_read_from_the_real_pointer() {
        let now = Instant::now();
        let mut linger = Linger::default();
        assert!(!linger.released(false), "nothing held, nothing released");
        linger.refresh(now, true, true);
        assert!(!linger.released(true), "still held");
        assert!(linger.released(false), "the menu just closed");
        // The pointer was on the notch: hover resumed (engaged), so the release arms no grace.
        assert_eq!(linger.refresh(now, false, false), None);
        assert!(!linger.released(false), "seen once");
    }
    #[test]
    fn returning_to_the_notch_does_not_arm_a_leave_on_popup_dismissal() {
        let now = Instant::now();
        let mut linger = Linger::default();
        assert_eq!(linger.refresh(now, true, false), None);
        assert_eq!(linger.refresh(now, false, false), None);
        linger.leave(now);
        linger.clear();
        assert_eq!(linger.refresh(now, false, false), None);
    }
    #[test]
    fn a_lost_capture_or_a_leave_ends_the_dock_gesture_without_a_click() {
        let (a, b) = (HWND(2 as *mut _), HWND(3 as *mut _));
        let (wa, wb) = (2, 3);
        let arm = |drag: &mut Option<Drag>, press: &mut Option<dock::Press>, window| {
            *press = Some(dock::Press::new(window, Some(Hit::Slot(0)), &[]));
            *drag = Some(Drag {
                from: 0,
                origin: dock::Press::new(window, Some(Hit::Slot(0)), &[]),
                x: 0,
                active: true,
                at: 0,
                gap: Tween::rest(0.0),
                group: None,
                touch: None,
            });
        };
        let (mut drag, mut press) = (None, None);
        // Capture lost: a gesture of this dock ends whole; another dock's is left alone.
        arm(&mut drag, &mut press, wa);
        cancel_dock_gesture(&mut drag, &mut press, b, false);
        assert!(drag.is_some() && press.is_some());
        cancel_dock_gesture(&mut drag, &mut press, a, false);
        assert!(drag.is_none() && press.is_none());
        // A leave ends a gesture whose dock no longer holds the capture (the held case: host's capture test).
        arm(&mut drag, &mut press, wb);
        cancel_dock_gesture(&mut drag, &mut press, b, true);
        assert!(drag.is_none() && press.is_none());
    }
    #[test]
    fn a_drag_whose_app_left_its_slot_no_longer_holds_it() {
        use crate::window_model::Identity;
        let item = |id: &str| dock::DockItem {
            members: Vec::new(),
            letter: None,
            identity: Identity::Application(id.into()),
            executable: None,
            windows: Vec::new(),
            active: false,
            badge: dock::Badge::None,
            recent: false,
        };
        let drag = Drag {
            from: 0,
            origin: dock::Press::new(7, Some(Hit::Slot(0)), &[item("A"), item("B")]),
            x: 0,
            active: true,
            at: 0,
            gap: Tween::rest(0.0),
            group: None,
            touch: None,
        };
        let dock = HWND(7 as *mut _);
        assert!(drag.holds(dock, &[item("A"), item("B")]));
        // A was removed and B slid into slot 0, or the dock is another one.
        assert!(!drag.holds(dock, &[item("B")]));
        assert!(!drag.holds(HWND(8 as *mut _), &[item("A"), item("B")]));
    }
}

/// Keyboard control of one notch (`cook/design/notch-keys.md`): Ctrl+Alt+N gave it the foreground, so keys arrive
/// as its own `WM_KEYDOWN`; no hook, no timer.
pub(super) struct KeysMode {
    notch: HWND,
    focus: Focus,
    /// The window in front before; Esc and the shortcut give it the foreground back.
    previous: HWND,
    /// Where the pointer was last seen, so a repeated move at the same spot keeps the ring.
    pointer: POINT,
}

/// Whether `now` differs from the `last` pointer spot (which becomes `now`). Windows repeats a mouse-move at the
/// same spot when a window repaints under a resting pointer: that is no move.
fn pointer_moved(last: &mut POINT, now: POINT) -> bool {
    std::mem::replace(last, now) != now
}

/// What the focus ring surrounds: a rail cell, or a page control in pixels from the body's corner.
#[derive(Clone, Copy)]
pub(super) enum Ring {
    Rail(usize),
    Body(Bounds),
}

impl Ring {
    /// The tab that lights as on hover: the keyboard's cell while it has one, none while it is in the page,
    /// the pointer's `hover` otherwise.
    pub(super) fn open_cell(ring: Option<Ring>, hover: Option<usize>) -> Option<usize> {
        match ring {
            Some(Ring::Rail(at)) => Some(at),
            Some(Ring::Body(_)) => None,
            None => hover,
        }
    }
    /// The ring's control in window pixels at `progress`; none while it is not drawn.
    pub(super) fn window(
        self,
        (width, dpi): (i32, u32),
        progress: f32,
        media: bool,
        rail: Option<layout::Rail>,
    ) -> Option<Bounds> {
        match self {
            Ring::Rail(index) => {
                rail.filter(|_| motion::reveal(progress) > 0.0)?;
                let body = layout::notch_body(width, dpi, layout::notch_shape(progress, media));
                let cell = layout::scaled_bounds(layout::rail_cell(index), dpi);
                Some(Bounds {
                    x: cell.x + body.left,
                    ..cell
                })
            }
            Ring::Body(control) => (motion::reveal(progress) >= 1.0).then(|| {
                let body = layout::notch_body(width, dpi, layout::notch_shape(progress, media));
                Bounds {
                    x: control.x + body.left,
                    ..control
                }
            }),
        }
    }
}

impl Desktop {
    /// Ctrl+Alt+N: while keys mode holds, closes the notch and gives the earlier window the foreground back.
    /// Otherwise it toggles the notches as before, and an opening gives the notch on the foreground window's
    /// monitor the keys (never one hidden, under a full-screen app or showing the strip).
    pub(super) fn notch_shortcut(&mut self) {
        // SAFETY: scalar foreground query.
        let front = unsafe { GetForegroundWindow() };
        if self
            .notch_keys
            .as_ref()
            .is_some_and(|keys| keys.notch == front)
        {
            self.leave_keys(true);
            return self.toggle_notch();
        }
        self.leave_keys(false);
        let open = |s: &Surface| s.kind() == SurfaceKind::Notch && s.motion.target() >= 1.0;
        let was_open = self.surfaces.iter().any(open);
        self.toggle_notch();
        if was_open {
            return;
        }
        let device = dock::foreground_key().and_then(native_window::foreground_monitor);
        let notches: Vec<&Surface> = (self.surfaces.iter())
            .filter(|s| open(s) && s.visible && !matches!(s.role, Role::Notch { strip: true, .. }))
            .collect();
        // The foreground window's monitor; with none known, only a single notch is unambiguous.
        let notch = (notches.iter())
            .find(|s| Some(&s.monitor) == device.as_ref())
            .or(notches.first().filter(|_| notches.len() == 1))
            .map(|s| s.window.0);
        let Some(notch) = notch.filter(|&notch| take_foreground(notch)) else {
            return;
        };
        let (active, _) = self.rail_place();
        let mut pointer = POINT::default();
        // SAFETY: writes the cursor position into a local; on failure the first move hides the ring, as before.
        let _ = unsafe { GetCursorPos(&mut pointer) };
        self.notch_keys = Some(KeysMode {
            notch,
            focus: Focus::Rail(active),
            previous: front,
            pointer,
        });
        self.show_focus();
    }
    /// The shown page's rail position and the rail's cell count (one with no rail).
    fn rail_place(&self) -> (usize, usize) {
        let live = self.pages.track(&self.media).is_some();
        self.pages
            .rail(live)
            .map_or((0, 1), |rail| (rail.active, rail.count))
    }
    /// Ends keys mode: the ring goes, and with `restore` the earlier window gets the foreground back.
    pub(super) fn leave_keys(&mut self, restore: bool) {
        let Some(keys) = self.notch_keys.take() else {
            return;
        };
        if let Some(surface) = self.surfaces.iter_mut().find(|s| s.window.0 == keys.notch) {
            surface.ring = None;
            surface.rail_fx.aim(surface.tab_hover);
            surface.request(Repaint::Full);
            surface.live = true;
        }
        // SAFETY: scalar calls; a closed window fails the check and is left alone. ROQA is in front, so Windows
        // lets it hand the foreground back.
        unsafe {
            if restore && IsWindow(Some(keys.previous)).as_bool() {
                let _ = SetForegroundWindow(keys.previous);
            }
        }
    }
    /// Draws the ring where the focus is, after clamping it to what the page shows now (the pointer may have
    /// changed the page): the tab lights as on hover.
    fn show_focus(&mut self) {
        let Some(notch) = self.keys_notch() else {
            return;
        };
        let targets = self.page_targets(notch);
        let (active, _) = self.rail_place();
        let Some(keys) = self.notch_keys.as_mut() else {
            return;
        };
        keys.focus = match keys.focus {
            Focus::Page(at) if at < targets.len() => Focus::Page(at),
            _ => Focus::Rail(active),
        };
        let surface = &mut self.surfaces[notch];
        let (ring, cell) = match keys.focus {
            Focus::Rail(at) => (Ring::Rail(at), Some(at)),
            Focus::Page(at) => (Ring::Body(targets[at].0), None),
        };
        surface.ring = Some(ring);
        surface.rail_fx.aim(cell);
        surface.request(Repaint::Full);
        surface.live = true;
    }
    fn keys_notch(&self) -> Option<usize> {
        let keys = self.notch_keys.as_ref()?;
        self.surfaces.iter().position(|s| s.window.0 == keys.notch)
    }
    /// A message to the keys-mode notch: a key acts, the pointer hides the ring (the next key shows it where it
    /// was), and losing the foreground ends keys mode.
    pub(super) fn notch_key(&mut self, message: &MSG) -> bool {
        if self
            .notch_keys
            .as_ref()
            .is_none_or(|keys| keys.notch != message.hwnd)
        {
            return false;
        }
        let Some(notch) = self.keys_notch() else {
            self.notch_keys = None;
            return false;
        };
        match message.message {
            native_window::DEACTIVATED => {
                self.leave_keys(false);
                return true;
            }
            WM_MOUSEMOVE => {
                let moved = (self.notch_keys.as_mut())
                    .is_some_and(|keys| pointer_moved(&mut keys.pointer, message.pt));
                let surface = &mut self.surfaces[notch];
                if moved && surface.ring.is_some() {
                    surface.ring = None;
                    surface.request(Repaint::Full);
                }
                return false;
            }
            WM_KEYDOWN => {}
            // Now that the notch can have focus, Alt+F4 and Alt's window menu must not reach it.
            WM_SYSKEYDOWN | WM_SYSCHAR => return true,
            _ => return false,
        }
        // SAFETY: reads this thread's keyboard state as of the message being handled.
        let shift = unsafe { GetKeyState(VK_SHIFT.0.into()) } < 0;
        let vk = VIRTUAL_KEY(message.wParam.0 as u16);
        // Page Up and Page Down page the reader's passage; elsewhere they do nothing.
        if matches!(vk, VK_PRIOR | VK_NEXT) {
            self.reading_key(notch, vk, None);
            return true;
        }
        let key = match vk {
            VK_LEFT => Key::Left,
            VK_RIGHT => Key::Right,
            VK_UP => Key::Up,
            VK_DOWN => Key::Down,
            VK_TAB if shift => Key::BackTab,
            VK_TAB => Key::Tab,
            VK_RETURN | VK_SPACE => Key::Enter,
            VK_ESCAPE => Key::Esc,
            VK_HOME => Key::Home,
            VK_END => Key::End,
            _ => return true,
        };
        // Bit 30: the key was already down, a Windows auto-repeat. Enter and Space act once per press.
        if key == Key::Enter && message.lParam.0 & (1 << 30) != 0 {
            return true;
        }
        let targets = self.page_targets(notch);
        let (active, rails) = self.rail_place();
        let Some(focus) = self.notch_keys.as_ref().map(|keys| keys.focus) else {
            return true;
        };
        let at = match focus {
            Focus::Page(at) if at < targets.len() => Some(at),
            _ => None,
        };
        // Down and Up on the reader's passage step its lines instead of moving the focus.
        if matches!(key, Key::Up | Key::Down)
            && self.reading_key(notch, vk, at.map(|at| targets[at].0))
        {
            return true;
        }
        // A longer Shelf list scrolls under the focus at its first and last row in view.
        let edge = match key {
            Key::Down | Key::Tab => Some((layout::ROWS_SHOWN - 1, 1)),
            Key::Up | Key::BackTab => Some((0, -1)),
            _ => None,
        };
        if let Some((slot, by)) = edge
            && self.page() == Tab::Shelf
            && let Some(at) = at
        {
            let (count, top) = (self.shelf.count(), self.shelf.top());
            let on_edge = targets[at].0 == layout::list_row(slot, count, self.surfaces[notch].dpi);
            if on_edge && self.scroll_list(by) && self.shelf.top() != top {
                return true;
            }
        }
        let focus = at.map_or(Focus::Rail(active), Focus::Page);
        let slider = at.is_some_and(|at| targets[at].1);
        let next = match notch_keys::step(focus, key, active, rails, targets.len(), slider) {
            Step::Move(Focus::Rail(cell)) => {
                let visible = self.pages.tabs.visible();
                if let Some(&tab) = visible.as_slice().get(cell).filter(|_| cell != active) {
                    self.select_tab(tab);
                }
                Focus::Rail(cell)
            }
            Step::Move(page) => page,
            Step::Press => {
                if let Some(at) = at {
                    self.press_target(notch, targets[at].0);
                }
                focus
            }
            Step::Adjust(by) => {
                if let Some(level) = self.audio.level() {
                    self.audio
                        .set((f32::from(level.percent) / 100.0 + by).clamp(0.0, 1.0));
                }
                focus
            }
            Step::Close => {
                self.leave_keys(true);
                self.toggle_notch();
                return true;
            }
            Step::Stay => focus,
        };
        if let Some(keys) = self.notch_keys.as_mut() {
            keys.focus = next;
        }
        self.show_focus();
        true
    }
}
