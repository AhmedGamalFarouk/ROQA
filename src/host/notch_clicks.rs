//! Clicks on the notch: its buttons, widgets, month and the pressed controls.

use super::*;
use crate::{ask_box::Ask, weather::Action};
use windows::Win32::{Foundation::POINT, UI::Input::KeyboardAndMouse::GetCapture};

#[derive(Clone, Copy, PartialEq)]
struct PaintedFooter {
    layout: layout::NoticeFooter,
    extra: power::Extra,
    started: Option<Instant>,
}

type NoticePress = (Instant, power::Extra, bool);
/// A notice by its start and kind: what a press on its row or buttons must still meet on release.
type Shown = (Instant, power::Extra);
/// A Deny or Allow button: the notice it was on, and its slot from the right (`layout::notice_button_at`).
type ButtonPress = (Instant, power::Extra, usize);

/// What a press on a notch page landed on, by what it is and not by its place: a copy or a due reminder moves the rows
/// under a pointer that is down. Memory only.
#[derive(Clone, PartialEq, Eq)]
pub(super) enum Pressed {
    /// A button under a Weather or Prayer message (`message_buttons`), by its place in the row.
    Chip(Tab, Action, usize),
    /// A clip of the Copied list by its text, on its remove cross or on the rest of it.
    Clip { text: String, remove: bool },
    /// A waiting reminder's cancel.
    Reminder((u64, String)),
}

/// The buttons under a Weather or Prayer message, as `layout::page_button_at` takes them: two ways to say the city, or
/// one to read again. A running read leaves its dim one inert.
fn message_buttons(action: Action) -> (usize, bool) {
    match action {
        Action::SetCity => (2, true),
        Action::Refresh(false) => (1, false),
        Action::Refresh(true) | Action::None => (0, false),
    }
}

/// A release acts only on the button it was pressed on, on the same shown notice, with the capture kept.
fn same_button(pressed: ButtonPress, captured: bool, over: Option<ButtonPress>) -> bool {
    captured && over == Some(pressed)
}

/// The live notice, as a press may carry it: only when it is the one drawn on the last frame.
fn painted_identity(shown: Option<Shown>, live: Option<Shown>) -> Option<Shown> {
    live.filter(|&live| shown == Some(live))
}

/// A button-up while a volume drag is held ends the drag; no notice may take it first.
fn ends_drag(message: u32, dragging: bool) -> bool {
    message == WM_LBUTTONUP && dragging
}

/// A release closes a plain row only for a press that carried the painted identity, and only over the row.
fn row_closes(pressed: Option<Shown>, painted: Option<Shown>, on: bool) -> bool {
    on && pressed.is_some() && pressed == painted
}

impl PaintedFooter {
    fn identity(self) -> Option<NoticePress> {
        Some((self.started?, self.extra, self.layout.compact))
    }
}

#[derive(Default)]
pub(super) struct NoticeInput {
    pub(super) grace: super::notice_grace::Grace,
    pub(super) glance_dirty: bool,
    presentation: Option<bool>,
    footer: Option<PaintedFooter>,
    // A press anywhere in the notice is consumed. Only a press on its action carries an identity.
    press: Option<Option<NoticePress>>,
    // The footer part that press began on (a quiet or primary button), which its release must meet.
    part: Option<layout::Part>,
    // A press on the Eject, Deny or Allow button of the shown notice; the release must meet the same one.
    button: Option<ButtonPress>,
    // A press on a plain notice row is consumed; it carries an identity only when that row was painted. Its release
    // closes the row only while that is still the painted notice.
    row: Option<Option<Shown>>,
    // The notice painted on the last frame (not a footer), so a press on one never drawn is stale.
    shown: Option<Shown>,
    stationary: Option<(i32, i32)>,
    hover_dirty: bool,
    /// The painted button capsule under the pointer; it draws lifted (`graphics::notice_footer`).
    pub(super) hover: Option<layout::Part>,
}

impl NoticeInput {
    pub(super) fn painted(
        &mut self,
        presentation: Option<bool>,
        layout: Option<layout::NoticeFooter>,
        extra: power::Extra,
        started: Option<Instant>,
    ) {
        // A plain row or its buttons: the notice this frame drew, so a press on one that arrived since is stale.
        self.shown = started
            .filter(|_| !extra.footer())
            .map(|started| (started, extra));
        let footer = layout.map(|layout| PaintedFooter {
            layout,
            extra,
            started,
        });
        if footer != self.footer {
            self.glance_dirty = true;
            if let Some(pressed) = &mut self.press
                && *pressed != footer.and_then(PaintedFooter::identity)
            {
                *pressed = None;
            }
            self.hover_dirty |= [self.footer, footer]
                .into_iter()
                .flatten()
                .any(|footer| footer.extra.row() && footer.started.is_some());
            self.footer = footer;
        }
        if presentation == Some(true) && self.presentation != presentation {
            let mut at = POINT::default();
            // SAFETY: reads the pointer position into a valid output buffer.
            self.stationary = unsafe { GetCursorPos(&mut at) }.ok().map(|()| (at.x, at.y));
        }
        self.presentation = presentation;
    }

    pub(super) fn hide(&mut self) {
        self.painted(None, None, power::Extra::None, None);
        self.stationary = None;
        self.press = None;
        self.button = None;
        self.row = None;
        self.hover = None;
        self.grace = Default::default();
    }
}

impl Surface {
    pub(super) fn notice_limits_glance(&self) -> bool {
        self.motion.target() < 1.0 && self.notice_input.presentation.is_some()
    }

    pub(super) fn notice_hover(&mut self, over: bool, message: &MSG) {
        if self.notice_input.stationary == Some((message.pt.x, message.pt.y)) {
            return;
        }
        self.notice_input.stationary = None;
        if !over || !self.notice_glance(message.lParam) {
            self.notice_input.grace.consumed = false;
        }
        let over = over && (!self.notice_limits_glance() || self.notice_glance(message.lParam));
        self.set_notch_hover(over);
    }

    fn notice_glance(&self, lparam: LPARAM) -> bool {
        layout::notice_glance_at(self.bounds.width, self.dpi, point(lparam))
    }
}

impl Desktop {
    /// Media control input on a notch: a click on a control. Returns whether `message` is consumed.
    pub(super) fn notch_input(&mut self, message: &MSG) -> bool {
        let Some(notch) = self
            .surfaces
            .iter()
            .position(|s| s.kind() == SurfaceKind::Notch && s.window.0 == message.hwnd)
        else {
            return false;
        };
        if self.notch_key(message) {
            return true;
        }
        // Every button-up ends the press, whichever early return follows; only `click_control` may act on it.
        let armed = if message.message == WM_LBUTTONUP {
            self.surfaces[notch].pressed.take()
        } else {
            None
        };
        // A release that ends a volume drag is the drag's, whatever notice it lands on.
        let dragging = ends_drag(message.message, self.surfaces[notch].grip.drag);
        if message.message == WM_LBUTTONUP
            && self.surfaces[notch].rail_fx.down.is_some()
            && !dragging
            && self.rail_input(notch, message)
        {
            return true;
        }
        if self.footer_input(notch, message) {
            return true;
        }
        if !dragging
            && (self.notice_button_input(notch, message) || self.notice_input(notch, message))
        {
            return true;
        }
        if !dragging && self.rail_input(notch, message) {
            return true;
        }
        self.shot_input(notch, message);
        if message.message == WM_LBUTTONUP {
            self.pages.touch();
        }
        if message.message == WM_LBUTTONUP && self.surfaces[notch].grip.drag {
            self.surfaces[notch].end_grip();
            return true;
        }
        if message.message == WM_LBUTTONDOWN {
            self.surfaces[notch].pressed = self.pressed_at(notch, message.lParam);
        }
        if message.message != WM_LBUTTONUP {
            return false;
        }
        self.surfaces[notch].pressed = armed;
        let clicked = self.click_control(notch, message.lParam);
        self.surfaces[notch].pressed = None;
        clicked
    }
    /// What a press at `lparam` lands on: a click is a press and a release on this same one (`Surface::pressed`).
    fn pressed_at(&self, notch: usize, lparam: LPARAM) -> Option<Pressed> {
        match self.page() {
            Tab::Shelf => self.clip_at(notch, point(lparam)),
            Tab::Timer => self.reminder_at(notch, point(lparam)),
            _ => self.recovery_chip_at(notch, lparam),
        }
    }
    /// The waiting reminder whose cancel is at a window point; the rows show while no countdown does.
    fn reminder_at(&self, notch: usize, at: (i32, i32)) -> Option<Pressed> {
        let now = Instant::now();
        let view = self.pages.timer_view(&self.timers, now);
        if view.is_some_and(|view| !view.done) {
            return None;
        }
        let surface = &self.surfaces[notch];
        let waiting = self.pages.reminders.waiting();
        let index = layout::remind_cancel_at(
            surface.bounds.width,
            surface.dpi,
            surface.motion.value(now),
            self.pages.track(&self.media).is_some(),
            waiting.len(),
            at,
        )?;
        waiting.get(index).cloned().map(Pressed::Reminder)
    }
    /// The button of the Weather or Prayer page's message under `lparam`.
    fn recovery_chip_at(&self, notch: usize, lparam: LPARAM) -> Option<Pressed> {
        let page = self.page();
        let action = match page {
            Tab::Weather => self.pages.weather.action,
            Tab::Prayer => self.pages.prayer.action,
            _ => return None,
        };
        let surface = &self.surfaces[notch];
        let progress = surface.motion.value(Instant::now());
        let live = self.pages.track(&self.media).is_some();
        layout::page_button_at(
            surface.bounds.width,
            surface.dpi,
            progress,
            live,
            message_buttons(action),
            point(lparam),
        )
        .map(|button| Pressed::Chip(page, action, button))
    }
    fn footer_input(&mut self, notch: usize, message: &MSG) -> bool {
        let surface = &mut self.surfaces[notch];
        let input = &mut surface.notice_input;
        if matches!(message.message, WM_LBUTTONDOWN | WM_CAPTURECHANGED) {
            input.press = None;
            input.button = None;
        }
        let footer = input.footer;
        let at = point(message.lParam);
        let row = footer.is_some_and(|footer| footer.layout.hit(at, layout::Part::Row));
        let part = footer.and_then(|footer| {
            [
                layout::Part::Primary,
                layout::Part::Quiet,
                layout::Part::Dismiss,
            ]
            .into_iter()
            .find(|&part| footer.layout.hit(at, part))
        });
        let current = footer.filter(|footer| {
            footer.started.is_some()
                && footer.started == self.power.started()
                && footer.extra == self.power.extra()
        });
        if matches!(message.message, WM_MOUSEMOVE | WM_MOUSELEAVE)
            && (footer.is_some() || self.power.extra().footer())
        {
            // A dhikr notice's whole row lights while a click on it opens something: the reading page for the
            // adhkar, the Dhikr tab (when it is on) for a random one.
            let opens = self.pages.tabs.on(Tab::Dhikr)
                || matches!(self.power.extra(), power::Extra::Adhkar { .. });
            let beads = current.is_some_and(|footer| footer.extra.mark() == power::Mark::Beads);
            let hover = part
                .or_else(|| (row && beads && opens).then_some(layout::Part::Row))
                .filter(|_| message.message == WM_MOUSEMOVE && current.is_some());
            if std::mem::replace(&mut surface.notice_input.hover, hover) != hover {
                surface.request(Repaint::Full);
            }
            self.power.hover(
                message.message == WM_MOUSEMOVE
                    && row
                    && current.is_some_and(|footer| footer.extra.row()),
                Instant::now(),
            );
            return false;
        }
        let action = current
            .filter(|footer| match footer.extra {
                extra if extra.row() => row,
                power::Extra::Snooze | power::Extra::Water | power::Extra::Eject(_) => {
                    part.is_some()
                }
                // Prayed, Later and Dismiss are its buttons; the rest of the row dismisses it too.
                power::Extra::Track(_) => row,
                power::Extra::Update(
                    power::Step::Offer | power::Step::OpenRelease | power::Step::Ready,
                ) => row,
                power::Extra::Update(power::Step::Checking) => false,
                power::Extra::Update(_) => part.is_some(),
                _ => false,
            })
            .and_then(PaintedFooter::identity);
        let apron = surface.notice_limits_glance() && !surface.notice_glance(message.lParam);
        match message.message {
            WM_LBUTTONDOWN if (row || apron) && !surface.grip.drag => {
                surface.notice_input.grace.consumed = true;
                surface.notice_input.press = Some(action);
                surface.notice_input.part = part;
                // SAFETY: captures to the owned notch during the press, including a release outside it.
                unsafe { SetCapture(surface.window.0) };
                true
            }
            WM_LBUTTONUP if surface.notice_input.press.is_some() => {
                let pressed = surface.notice_input.press.take().flatten();
                let began = surface.notice_input.part.take();
                // SAFETY: reads the calling thread's capture HWND.
                let captured = unsafe { GetCapture() } == surface.window.0;
                if captured {
                    // SAFETY: this notch still owns the capture it took on press.
                    let _ = unsafe { ReleaseCapture() };
                }
                let now = Instant::now();
                if let Some((_, extra, _)) =
                    action.filter(|_| captured && pressed == action && began == part)
                {
                    // The dhikr nudges: the adhkar open their reading page, the rest the Dhikr tab when it is on.
                    if extra.mark() == power::Mark::Beads && self.power.settled(now) {
                        self.adhkar_clicked();
                    }
                    // Mute: the adhan stops, then the row retires like any button row below.
                    if extra == power::Extra::Peek(power::Mark::Prayer) && part.is_some() {
                        self.mute_prayer_sound();
                    }
                    if extra == power::Extra::Bell && self.power.settled(now) {
                        self.open_saved();
                    }
                    if extra == power::Extra::Toast && self.power.settled(now) {
                        let hwnd = self.surfaces[notch].window.0;
                        self.open_flyout(hwnd, crate::anchored::Kind::Notices);
                    }
                    // A tracking reminder: Prayed records the prayer, Later (when offered) asks again in a while;
                    // then the row retires like Later below (Dismiss, or a click elsewhere on it, only dismisses it).
                    if let power::Extra::Track(later) = extra
                        && self.power.settled(now)
                    {
                        self.track_notice_click(part, later);
                    }
                    // Snooze moves the water deadline, then the row retires like Later below.
                    if extra == power::Extra::Water
                        && part == Some(layout::Part::Quiet)
                        && self.power.settled(now)
                    {
                        self.snooze_water();
                    }
                    if extra == power::Extra::Snooze && part == Some(layout::Part::Quiet) {
                        if self.power.settled(now) {
                            self.snooze();
                        }
                    } else if extra == power::Extra::Water && part == Some(layout::Part::Primary) {
                        if self.power.settled(now) {
                            self.drink_from_notice();
                        }
                    } else if matches!(extra, power::Extra::Update(_))
                        && part == Some(layout::Part::Primary)
                    {
                        if self.power.settled(now) {
                            self.update_click();
                        }
                    } else if let power::Extra::Eject(letter) = extra {
                        if self.power.settled(now) {
                            self.eject_from_notice(letter);
                        }
                    } else if self.power.settled(now)
                        // Done and Later clear a button row like a row dismiss.
                        && if extra.buttons() > 0 {
                            self.power.clear()
                        } else {
                            self.power.clear_plain()
                        }
                    {
                        if self.promote_notice(now) {
                            self.present_notice();
                        } else {
                            if !self.shelf.shots.showing() {
                                self.close_retired_notice(extra);
                            }
                            self.request_notches(Repaint::Full, |_| true);
                        }
                        // After the row retired, so the Timer page it may open is not closed with it.
                        if let power::Extra::Hello(_) = extra {
                            self.hello_clicked(part == Some(layout::Part::Primary));
                        }
                        if let (power::Extra::Offer(offer), Some(button)) = (extra, part) {
                            self.offer_clicked(offer, button);
                        }
                        if let power::Extra::Catch(day) = extra
                            && part != Some(layout::Part::Quiet)
                        {
                            self.open_catch_up(day);
                        }
                    }
                }
                true
            }
            WM_LBUTTONUP => (row || apron) && !surface.grip.drag,
            _ => false,
        }
    }

    pub(super) fn refresh_footer_hover(&mut self) -> u32 {
        let mut dirty = false;
        for surface in &mut self.surfaces {
            dirty |= std::mem::take(&mut surface.notice_input.hover_dirty);
        }
        if !dirty || !self.power.extra().row() {
            return INFINITE;
        }
        let mut at = POINT::default();
        let mut on = false;
        // SAFETY: `at` is a valid buffer for the screen point.
        if unsafe { GetCursorPos(&mut at) }.is_ok() {
            // SAFETY: hit-tests the screen point without moving the pointer.
            let hwnd = unsafe { WindowFromPoint(at) };
            for surface in &mut self.surfaces {
                if surface.visible
                    && surface.window.0 == hwnd
                    && let Some(footer) = surface.notice_input.footer
                    && footer.started == self.power.started()
                {
                    let mut bounds = Default::default();
                    // SAFETY: reads the bounds of this owned HWND into a valid output buffer.
                    if unsafe { GetWindowRect(hwnd, &mut bounds) }.is_ok() {
                        on = footer
                            .layout
                            .hit((at.x - bounds.left, at.y - bounds.top), layout::Part::Row);
                        if on {
                            let _ = surface.track_pointer();
                        }
                    }
                }
            }
        }
        let now = Instant::now();
        self.power.hover(on, now);
        self.power
            .deadline()
            .map_or(INFINITE, |due| milliseconds_until(due, now))
    }

    /// A plain notice row: the pointer on it holds it, and a click on it that began on it closes it once it has
    /// settled, so a click meant for something under it is not taken. A click on the row is the row's: returns
    /// whether `message` is consumed, so it never reaches the controls under it.
    fn notice_input(&mut self, notch: usize, message: &MSG) -> bool {
        let surface = &self.surfaces[notch];
        if self.power.extra().footer() || surface.notice_input.footer.is_some() {
            return false;
        }
        let now = Instant::now();
        let media = self.pages.track(&self.media).is_some();
        let on = self.power.text().is_some()
            && layout::notice_row_at(
                surface.bounds.width,
                surface.dpi,
                surface.motion.value(now),
                surface.notice_fx.value(now),
                media,
                point(message.lParam),
            );
        let input = &mut self.surfaces[notch].notice_input;
        let live = self
            .power
            .started()
            .map(|started| (started, self.power.extra()));
        let painted = painted_identity(input.shown, live);
        match message.message {
            WM_MOUSEMOVE => self.power.hover(on, now),
            WM_MOUSELEAVE => {
                input.row = None;
                self.power.hover(false, now);
            }
            // A press on the row is the row's; it counts only if this notice was drawn.
            WM_LBUTTONDOWN if on => {
                input.grace.consumed = true;
                input.row = Some(painted);
                return true;
            }
            WM_LBUTTONUP => {
                let Some(pressed) = input.row.take() else {
                    return on;
                };
                // Its release is the row's too, wherever it lands and whatever the row became.
                if row_closes(pressed, painted, on)
                    && self.power.settled(now)
                    && self.power.clear_plain()
                {
                    if self.promote_notice(now) {
                        self.present_notice();
                    } else if !self.shelf.shots.showing() {
                        self.surfaces.iter_mut().for_each(Surface::close_alert);
                    }
                    self.request_notches(Repaint::Full, |_| true);
                }
                return true;
            }
            _ => {}
        }
        false
    }
    /// The Deny or Allow button of the shown notice under `lparam`.
    fn notice_button_at(&self, notch: usize, lparam: LPARAM) -> Option<ButtonPress> {
        let (started, extra) = (self.power.started()?, self.power.extra());
        let power::Extra::Ask(_) = extra else {
            return None;
        };
        let slots = 2;
        let surface = &self.surfaces[notch];
        let now = Instant::now();
        let progress = surface.motion.value(now);
        let entry = surface.notice_fx.value(now);
        let live = self.pages.track(&self.media).is_some();
        let (width, dpi) = (surface.bounds.width, surface.dpi);
        (0..slots)
            .find(|&slot| {
                layout::notice_button_at(width, dpi, progress, entry, live, slot, point(lparam))
            })
            .map(|slot| (started, extra, slot))
    }
    /// Deny and Allow act only on a press and a release on the same button of the same shown notice, with
    /// the capture kept between; any other press or release on a button is consumed and does nothing.
    fn notice_button_input(&mut self, notch: usize, message: &MSG) -> bool {
        let surface = &mut self.surfaces[notch];
        match message.message {
            WM_LBUTTONDOWN if !surface.grip.drag => {
                let Some(button) = self.notice_button_at(notch, message.lParam) else {
                    return false;
                };
                let surface = &mut self.surfaces[notch];
                // A button not yet drawn (a question that arrived since the last frame) is no press: consumed, never armed.
                let live = Some((button.0, button.1));
                if painted_identity(surface.notice_input.shown, live).is_none() {
                    return true;
                }
                surface.notice_input.button = Some(button);
                // SAFETY: captures to the owned notch during the press, including a release outside it.
                unsafe { SetCapture(surface.window.0) };
                true
            }
            WM_LBUTTONUP => {
                let pressed = surface.notice_input.button.take();
                let over = self.notice_button_at(notch, message.lParam);
                let Some(pressed) = pressed else {
                    // A release on a button with no press of its own is still the notice's, not a control under it.
                    return over.is_some();
                };
                // SAFETY: reads the calling thread's capture HWND.
                let captured = unsafe { GetCapture() } == self.surfaces[notch].window.0;
                if captured {
                    // SAFETY: this notch still owns the capture it took on press.
                    let _ = unsafe { ReleaseCapture() };
                }
                if same_button(pressed, captured, over) {
                    self.press_notice_button(pressed);
                }
                true
            }
            _ => false,
        }
    }
    /// The Eject button: by the identity read at arrival, never the letter, which may name another drive by now.
    fn eject_from_notice(&mut self, letter: char) {
        let volume = self
            .arrival
            .clone()
            .filter(|volume| volume.letter == letter);
        if volume.is_some_and(crate::system_os::eject_volume_in_background) {
            self.arrival = None;
            self.power.clear();
            self.pill_with(
                Some(format!("Ejecting {letter}:")),
                DRIVE_NOTICE,
                power::Extra::Peek(power::Mark::Drive),
            );
        } else {
            // The row keeps its Eject button so the click can be tried again; the notice waits behind it.
            self.show_notice("Still ejecting another drive.".into(), Instant::now());
        }
    }
    /// A Deny or Allow press that matched its release (`notice_button_input`).
    fn press_notice_button(&mut self, (_, extra, slot): ButtonPress) {
        match extra {
            power::Extra::Ask(hook) if self.power.settled(Instant::now()) => {
                let allow = slot == 0;
                let text = match (crate::ipc::answer(hook, allow), allow) {
                    (false, _) => "Too late. Answer in the terminal.",
                    (true, true) => "Allowed.",
                    (true, false) => "Denied.",
                };
                self.power.clear();
                self.pill_with(
                    Some(text.into()),
                    DEVICE_NOTICE,
                    power::Extra::Peek(power::Mark::Info),
                );
            }
            _ => {}
        }
    }
    /// A click on a drawn media control sends its command, one on the progress bar seeks, and one
    /// on the volume bar sets the volume; the notch stays nonactivating.
    fn click_control(&mut self, notch: usize, lparam: LPARAM) -> bool {
        // The mic dot, while it shows (in use, or muted), mutes or unmutes the mic, open or closed.
        let dots = self.pages.dots.alpha();
        if dots[0].max(dots[2]) > 0.0 {
            let surface = &self.surfaces[notch];
            let media = self.pages.track(&self.media).is_some();
            let progress = surface.motion.value(Instant::now());
            let dot = privacy::mic_dot(surface.bounds.width, surface.dpi, progress, media);
            if privacy::on_mic_dot(dot, surface.dpi, point(lparam)) {
                self.toggle_mic();
                return true;
            }
        }
        // An explicit glance click bypasses automatic hover guards. Notice presses returned above.
        let closed = &mut self.surfaces[notch];
        if (motion::click_to_open()
            || closed.notice_limits_glance() && closed.notice_glance(lparam))
            && closed.motion.target() < 1.0
            && let Role::Notch {
                intent, engaged, ..
            } = &mut closed.role
        {
            *engaged = true;
            open_notch(intent, &mut closed.motion);
            closed.live = true;
            return true;
        }
        let surface = &self.surfaces[notch];
        let (x, y) = point(lparam);
        let now = Instant::now();
        let progress = surface.motion.value(now);
        let (width, dpi) = (surface.bounds.width, surface.dpi);
        let live = self.pages.track(&self.media).is_some();
        let page = self.page();
        if page == Tab::Weather
            && let Some(half) = layout::days_switch_at(width, dpi, progress, live, (x, y))
        {
            if self.pages.set_days(half == 1) {
                self.request_notches(Repaint::Full, |_| true);
            }
            return true;
        }
        // Today: press a drop to fill up to it; press the last full one again to empty it.
        if page == Tab::Widgets
            && let Some(drop) =
                layout::water_drop_at(width, dpi, progress, live, self.pages.today.goal, (x, y))
        {
            let glasses = drop.saturating_add(u8::from(self.water_today() != drop + 1));
            self.press_widget(dock_menu::WidgetAction::WaterSet(glasses));
            return true;
        }
        // Prayer in Ramadan mode: the fasting tick chip (hidden before Imsak) flips today's tick.
        if page == Tab::Prayer
            && self.pages.fast_tick_visible()
            && layout::fast_tick_at(width, dpi, progress, live, (x, y))
        {
            self.toggle_fast();
            return true;
        }
        // The prayer calendar: its controls, and a cell opens that prayer's edit menu.
        if let Some(log) = self.pages.practice.track.log.as_ref() {
            let shape = (
                log.1.columns.len(),
                log.1.zoom == crate::tracking::Zoom::Month,
                log.1.next,
            );
            let hit = layout::prayer_log::hit_at(width, dpi, progress, live, (x, y), shape);
            if let Some(hit) = hit {
                self.log_click(notch, lparam, hit);
            }
            return hit.is_some();
        }
        // Prayer with tracking on: a chip marks its prayer (or clears the mark).
        if page == Tab::Prayer
            && let Some(index) = layout::dhikr::prayer_chip_at(width, dpi, progress, live, (x, y))
            && self.track_tap(index)
        {
            return true;
        }
        if self.pages.practice.reading.is_some() {
            if let Some(hit) =
                layout::dhikr::read_hit_at(width, dpi, progress, live, (x, y), self.reading_shown())
            {
                self.reading_click(hit);
                return true;
            }
        } else if page == Tab::Dhikr
            && let Some(hit) = layout::dhikr::hit_at(
                width,
                dpi,
                progress,
                live,
                (x, y),
                self.pages.practice.resets(),
            )
        {
            self.dhikr_click(hit);
            return true;
        }
        // Timer: the presets and Focus, or the controls of the countdown it shows. Weather and Prayer: what their
        // message offers.
        let view = self.pages.timer_view(&self.timers, now);
        let controls = timer::controls(view.as_ref());
        let beside = view.as_ref().is_some_and(|view| !view.done);
        let action = match page {
            Tab::Weather => self.pages.weather.action,
            Tab::Prayer => self.pages.prayer.action,
            _ => Action::None,
        };
        let buttons = if page == Tab::Timer {
            (controls.len(), beside)
        } else {
            message_buttons(action)
        };
        let idle = view.as_ref().is_none_or(|view| view.done);
        // The plain Media page's glance opens the tab it speaks for (a media status takes its row).
        if page == Tab::Media
            && self.pages.tabs.on(Tab::Media)
            && !live
            && self.media.view().status().is_none()
            && layout::glance_at(width, dpi, progress, (x, y))
        {
            if let Some(glance) = self.pages.glance(view.as_ref()) {
                self.select_tab(glance.tab);
            }
            return true;
        }
        if page == Tab::Timer
            && let Some(over) = self.reminder_at(notch, (x, y))
        {
            // One that came due since the press moved the others up: only the pressed one is cancelled.
            if self.surfaces[notch].pressed.take().as_ref() != Some(&over) {
                return true;
            }
            if let Pressed::Reminder(reminder) = &over {
                self.pages.reminders.cancel(reminder);
            }
            self.pages
                .reminders
                .write_to(&mut self.store, &mut self.pending, now);
            self.refresh_widget_popup(Button::Calendar);
            self.request_notches(Repaint::Full, |_| true);
            return true;
        }
        if page == Tab::Timer
            && idle
            && layout::remind_button_at(width, dpi, progress, live, (x, y))
        {
            self.open_ask(Ask::Remind(None));
            return true;
        }
        if page == Tab::Timer && idle && layout::watch_button_at(width, dpi, progress, live, (x, y))
        {
            self.timer_press(timer::Ctl::Watch, now);
            return true;
        }
        if let Some(button) = layout::page_button_at(width, dpi, progress, live, buttons, (x, y)) {
            if page == Tab::Timer {
                self.timer_press(controls[button], now);
            } else if self.surfaces[notch].pressed.take()
                == Some(Pressed::Chip(page, action, button))
            {
                // Weather and Prayer: only a press and a release on this same button.
                match (action, button) {
                    (Action::SetCity, 0) => {
                        let asked = self.find_place(|s| s.detect = true);
                        self.recover(asked, "Location");
                    }
                    (Action::SetCity, _) => self.open_ask(Ask::City),
                    _ => self.weather_refresh(),
                }
            }
            return true;
        }
        if page == Tab::Shelf {
            if let Some(index) = layout::shelf_switch_at(width, dpi, progress, live, (x, y)) {
                self.set_copied(index == 1);
                return true;
            }
            if self.shelf.copied {
                return self.click_clips(notch, (x, y));
            }
            if self.shelf.removed.is_some()
                && layout::shelf_action_at(width, dpi, progress, live, (x, y), true)
            {
                self.undo_shelf_removal();
                return true;
            }
            if layout::shelf_action_at(width, dpi, progress, live, (x, y), false) {
                self.start_file_picker();
                return true;
            }
            if let Some(index) = layout::list_remove_at(width, dpi, progress, live, false, (x, y))
                && let Some(entry) = self
                    .shelf
                    .shelf
                    .absolute(index)
                    .and_then(|index| self.shelf.shelf.entries().get(index))
            {
                let path = entry.path.clone();
                self.remove_shelf_entry(&path);
                return true;
            }
            if let Some(index) = layout::list_remove_at(width, dpi, progress, live, true, (x, y))
                && let Some(entry) = self
                    .shelf
                    .shelf
                    .absolute(index)
                    .and_then(|index| self.shelf.shelf.entries().get(index))
                    .filter(|entry| {
                        entry.check != crate::shelf::Check::Missing && entry.shot.is_none()
                    })
            {
                if let Err(error) = shelf_os::share(self.surfaces[notch].window.0, &entry.path) {
                    eprintln!("Share: {error}");
                    self.show_notice(launch::COULD_NOT.into(), Instant::now());
                }
                return true;
            }
            if let Some(index) = self.shelf_slot_at(notch, lparam) {
                // SAFETY: reads this thread's keyboard state as of the message being handled.
                let reveal = unsafe { GetKeyState(VK_CONTROL.0.into()) } < 0;
                self.open_shelf(index, reveal);
                return true;
            }
            return false;
        }
        if page != Tab::Media || !live {
            return false;
        }
        let players = self.pages.track(&self.media).map_or(0, |t| t.players.len());
        if let Some(player) = layout::player_at(width, dpi, progress, players, x, y) {
            self.media.choose(player);
        } else if let Some(mode) = layout::mode_at(width, dpi, progress, x, y) {
            self.media.mode(mode);
        } else if layout::output_at(width, dpi, progress, x, y) {
            self.show_output_popup(notch);
        } else if layout::media_cover_at(width, dpi, progress, x, y) {
            // Only a packaged player can be opened from its id; any other click on the cover does nothing.
            let target = self
                .media
                .packaged_player()
                .and_then(|id| crate::pins::launch_target(&Identity::Application(id)));
            let Some(target) = target else {
                return false;
            };
            self.run_dock_action(dock::Action::Launch(target));
        } else if let Some(control) = layout::media_control_at(width, dpi, progress, x, y) {
            self.press(control);
        } else if let Some(fraction) = layout::media_seek_at(width, dpi, progress, x, y) {
            self.media.seek(fraction);
        } else if let Some(volume) = layout::volume_at(width, dpi, progress, x, y) {
            self.audio.set(volume);
        } else {
            return false;
        }
        true
    }
    /// The shown page's keyboard stops in reading order (`cook/design/notch-keys.md`): each control's hit box in
    /// pixels from the body's corner, and whether it is the volume slider. Only what `click_control` acts on.
    pub(super) fn page_targets(&self, notch: usize) -> Vec<(Bounds, bool)> {
        use layout::dhikr;
        let dpi = self.surfaces[notch].dpi;
        let at = |rect| layout::scaled_bounds(rect, dpi);
        let track = self.pages.track(&self.media);
        let page = self.page();
        let mut stops = Vec::new();
        let action = match page {
            Tab::Weather => self.pages.weather.action,
            Tab::Prayer => self.pages.prayer.action,
            _ => Action::None,
        };
        if self.pages.practice.reading.is_some() {
            return dhikr::read_targets(self.reading_shown())
                .into_iter()
                .map(|(rect, _)| (at(rect), false))
                .collect();
        }
        if let Some((_, view)) = &self.pages.practice.track.log {
            let month = view.zoom == crate::tracking::Zoom::Month;
            return layout::prayer_log::targets(view.columns.len(), month, view.next)
                .into_iter()
                .map(|(rect, _)| (at(rect), false))
                .collect();
        }
        match (page, track) {
            (Tab::Media, None) => {
                let view = self.pages.timer_view(&self.timers, Instant::now());
                if self.pages.tabs.on(Tab::Media)
                    && self.media.view().status().is_none()
                    && self.pages.glance(view.as_ref()).is_some()
                {
                    stops.push(at(layout::GLANCE));
                }
            }
            (Tab::Media, Some(track)) => {
                let players = track.players.len();
                stops.push(at(layout::MEDIA_COVER));
                stops.extend(layout::media_controls(dpi));
                let mut all: Vec<_> = stops.into_iter().map(|b| (b, false)).collect();
                all.push((layout::volume_bar(dpi), true));
                if self.audio.output().is_some() {
                    all.push((layout::output_button(dpi), false));
                }
                if players >= 2 {
                    all.extend((0..players).map(|i| (layout::player_chip(dpi, players, i), false)));
                }
                all.extend((0..2).map(|i| (layout::mode_chip(dpi, i), false)));
                return all;
            }
            (Tab::Weather, _) => {
                if self.pages.weather.message.is_none() {
                    stops.extend((0..2).map(|half| layout::days_switch(dpi, half)));
                }
            }
            (Tab::Prayer, _) => {
                if self.pages.fast_tick_visible() {
                    stops.push(at(layout::FAST_TICK));
                }
                if self.pages.prayer.tracking.is_some() {
                    stops.extend((0..5).map(|i| layout::prayer_chip(i, dpi)));
                }
            }
            (Tab::Timer, _) => {
                let view = self.pages.timer_view(&self.timers, Instant::now());
                let count = timer::controls(view.as_ref()).len();
                let idle = view.as_ref().is_none_or(|view| view.done);
                let beside = if idle { 0 } else { count };
                stops.extend((0..count).map(|i| layout::page_button(i, beside, dpi)));
                if idle {
                    stops.extend([layout::remind_button(dpi), layout::watch_button(dpi)]);
                    let waiting = self.pages.reminders.waiting().len();
                    stops.extend(
                        (0..waiting.min(layout::REMIND_ROWS))
                            .map(|i| layout::remind_cancel(i, dpi)),
                    );
                }
            }
            (Tab::Shelf, _) => {
                stops.extend((0..2).map(|i| layout::shelf_switch(dpi, i)));
                if self.shelf.copied {
                    if !self.shelf.clips.is_empty() {
                        stops.push(layout::copied_button(dpi, false));
                    }
                    stops.push(layout::copied_button(dpi, true));
                } else {
                    stops.push(layout::shelf_action(dpi, false));
                    if self.shelf.shelf.is_empty() {
                        stops.push(layout::shelf_zone(dpi));
                    }
                }
                let count = self.shelf.count();
                stops.extend(
                    (0..count.min(layout::ROWS_SHOWN)).map(|i| layout::list_row(i, count, dpi)),
                );
                if self.shelf.removed.is_some() && !self.shelf.copied {
                    stops.push(layout::shelf_action(dpi, true));
                }
            }
            (Tab::Widgets, _) => {
                let goal = self.pages.today.goal;
                stops.extend((0..goal).map(|i| at(layout::water_drop(goal, i.into()).0)));
            }
            (Tab::Dhikr, _) => {
                if self.pages.practice.resets() {
                    stops.push(at(dhikr::RESET));
                }
                stops.extend([at(dhikr::MORNING), at(dhikr::EVENING)]);
                stops.push(at(dhikr::BEAD));
                stops.extend((0..4).map(|i| at(dhikr::chip(i))));
            }
            _ => {}
        }
        stops.extend(match message_buttons(action) {
            (count, true) => (0..count)
                .map(|i| layout::page_button(i, count, dpi))
                .collect(),
            (count, false) => vec![layout::recovery_button(dpi); count],
        });
        stops.into_iter().map(|b| (b, false)).collect()
    }
    /// A key pressed control `control` (from `page_targets`): the same click its middle would get.
    pub(super) fn press_target(&mut self, notch: usize, control: Bounds) {
        let surface = &self.surfaces[notch];
        let media = self.pages.track(&self.media).is_some();
        let shape = layout::notch_shape(surface.motion.value(Instant::now()), media);
        let body = layout::notch_body(surface.bounds.width, surface.dpi, shape);
        let x = body.left + control.x + control.width / 2;
        let y = control.y + control.height / 2;
        let lparam = LPARAM(((y as u16 as isize) << 16) | x as u16 as isize);
        // A chip or a row acts on a press and a release on it; a key is both.
        self.surfaces[notch].pressed = self.pressed_at(notch, lparam);
        self.click_control(notch, lparam);
        self.surfaces[notch].pressed = None;
    }
    /// Presses a shown media control or the mute toggle.
    pub(super) fn press(&mut self, control: usize) {
        if control != audio::MUTE {
            self.media.command(control);
        } else if self.pages.track(&self.media).is_some() {
            self.audio.toggle_mute();
        }
    }
}

impl Pages {
    pub(super) fn fast_tick_visible(&self) -> bool {
        self.practice.track.log.is_none()
            && self.prayer.fast.as_ref().is_some_and(|f| f.tick.is_some())
    }

    /// The closed notch's prayer line (`prayer_tab::pill_line`), with the setting on and the times known.
    pub(super) fn closed_prayer(&self) -> Option<[String; 2]> {
        self.pill_prayer
            .then(|| prayer_tab::pill_line(&self.prayer))
            .flatten()
    }

    /// The plain Media page's glance (`tabs::glance`), with the next waiting reminder as (seconds until due, clock time); the paint and the click both read this.
    pub(super) fn glance(&self, view: Option<&timer::View>) -> Option<crate::tabs::Glance> {
        let reminder = self.reminders.wait_secs(timer::wall_now()).map(|left| {
            let day = i64::from(prayer_os::local_now().secs);
            (left, prayer_os::time_label((day + left as i64) as i32))
        });
        crate::tabs::glance(&self.tabs, view, &self.prayer, &self.weather, reminder)
    }
    /// The Weather page's switch: shows its hours or its days, unless the page shows a message instead of data. True
    /// when that changes what shows.
    pub(super) fn set_days(&mut self, days: bool) -> bool {
        let to = if days { 1.0 } else { 0.0 };
        if self.weather.message.is_some() || self.days_fx.target() == to {
            return false;
        }
        self.days_fx.retarget(to, motion::PAGE_TIME, motion::SLIDE);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_acts_only_on_its_own_press_and_release() {
        let (now, ask) = (Instant::now(), power::Extra::Ask(7));
        let deny = (now, ask, 0);
        assert!(same_button(deny, true, Some(deny)));
        assert!(!same_button(deny, false, Some(deny)), "capture lost");
        assert!(!same_button(deny, true, None), "released off the buttons");
        assert!(
            !same_button(deny, true, Some((now, ask, 1))),
            "the other button"
        );
        let later = now + Duration::from_secs(1);
        assert!(
            !same_button(deny, true, Some((later, ask, 0))),
            "a replaced notice"
        );
        assert!(!same_button(
            deny,
            true,
            Some((now, power::Extra::Ask(8), 0))
        ));
        assert!(!same_button(
            deny,
            true,
            Some((now, power::Extra::Eject('E'), 0))
        ));
    }

    #[test]
    fn a_press_meets_only_the_notice_that_was_drawn() {
        let (now, ask) = (Instant::now(), power::Extra::Ask(7));
        let drawn = Some((now, ask));
        assert_eq!(painted_identity(drawn, drawn), drawn);
        assert_eq!(painted_identity(None, drawn), None, "nothing drawn yet");
        let arrived = Some((now + Duration::from_secs(1), ask));
        assert_eq!(
            painted_identity(drawn, arrived),
            None,
            "arrived since the last frame"
        );
        assert_eq!(painted_identity(drawn, None), None);
    }

    #[test]
    fn a_release_during_a_volume_drag_belongs_to_the_drag() {
        assert!(ends_drag(WM_LBUTTONUP, true));
        assert!(!ends_drag(WM_LBUTTONUP, false));
        assert!(!ends_drag(WM_MOUSEMOVE, true));
    }

    #[test]
    fn a_plain_row_closes_only_for_the_press_it_drew() {
        let (now, plain) = (Instant::now(), power::Extra::None);
        let drawn = Some((now, plain));
        assert!(row_closes(drawn, drawn, true));
        assert!(!row_closes(drawn, drawn, false), "released off the row");
        assert!(
            !row_closes(None, drawn, true),
            "the press was on an undrawn row"
        );
        let replaced = Some((now + Duration::from_secs(1), plain));
        assert!(
            !row_closes(drawn, replaced, true),
            "a replacement in the same slot"
        );
        assert!(!row_closes(None, None, true));
    }

    #[test]
    fn the_prayer_calendar_hides_the_ramadan_tick_under_its_fajr_row() {
        use crate::tracking::{Calendar, CalendarView, Zoom};

        let mut pages = Pages::new(&Settings::default(), Tab::Prayer);
        pages.prayer.fast = Some(prayer_tab::Fasting {
            tick: Some(false),
            ..Default::default()
        });
        assert!(pages.fast_tick_visible());
        pages.practice.track.log =
            Some((Calendar::new(Zoom::Week, 20_797), CalendarView::default()));
        assert!(!pages.fast_tick_visible());
        pages.practice.end_pages();
        assert!(pages.fast_tick_visible());
    }

    #[test]
    fn the_weather_page_switches_only_with_data_and_keeps_its_choice() {
        let mut pages = Pages::new(&Settings::default(), Tab::Weather);
        pages.weather.message = Some("Loading the weather.");
        assert!(!pages.set_days(true), "nothing to switch");
        assert_eq!(pages.days_fx.target(), 0.0);
        pages.weather.message = None;
        assert!(pages.set_days(true));
        assert!(!pages.set_days(true), "the half that shows does nothing");
        assert_eq!(pages.days_fx.target(), 1.0);
        let landed = Instant::now() + motion::PAGE_TIME;
        assert!(!pages.days_fx.running(landed), "no frames at rest");
        assert!(pages.tabs.select(Tab::Shelf, true));
        assert_eq!(pages.days_fx.target(), 1.0, "a tab switch keeps days");
        assert!(pages.set_days(false));
        assert_eq!(pages.days_fx.target(), 0.0);
    }
}
