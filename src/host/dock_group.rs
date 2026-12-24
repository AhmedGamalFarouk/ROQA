//! The dock's Group button (`cook/design/dock-widget-group.md`): one button for the Weather, Prayer, Calendar, Water
//! and System tiles, grouped by choice or on overflow. Hover or click opens it as a strip of the tiles (`dock_strip.rs`) or as a
//! card of rows (`Item::Tile`); the choice is temporary while the owner compares them (`dock_group_card`).
use super::*;
use crate::dock_strip::{self, Strip};

/// The widget tiles that count against the dock's visible-tile limit: with the group on, only the Timer, since the
/// group button is one button and the grouped tiles are not on the dock.
pub(super) fn limit_widgets(
    mut shown: [bool; 6],
    order: [u8; 6],
    limit: usize,
    grouped: bool,
) -> [bool; 6] {
    let mut remaining = limit;
    for index in order.map(usize::from) {
        if grouped && index < 5 {
            continue;
        }
        let show = &mut shown[index];
        *show &= remaining > 0;
        remaining -= usize::from(*show);
    }
    shown
}

/// The tiles that stay on the dock and the tile whose slot the group button takes (the first grouped one). With the
/// group off, or none of its five ticked, nothing changes.
pub(super) fn split_group(
    shown: [bool; 6],
    order: [u8; 6],
    grouped: bool,
) -> ([bool; 6], Option<Button>) {
    let first = order
        .map(usize::from)
        .into_iter()
        .find(|&index| index < 5 && shown[index])
        .filter(|_| grouped);
    let mut dock = shown;
    if first.is_some() {
        dock[..5].fill(false);
    }
    (dock, first.map(|index| Button::WIDGETS[index]))
}

const NAMES: [&str; 5] = ["Weather", "Prayer", "Calendar", "Water", "System"];

impl Desktop {
    /// What the docks lay out: the visible tiles less the grouped ones, and the group's place.
    pub(super) fn grouped_widgets(&self) -> ([bool; 6], Option<Button>) {
        let (shown, grouped) = self.dock_widget_state();
        split_group(shown, self.settings.dock_buttons.order, grouped)
    }

    /// With these tiles on the dock, some dock cannot show every app slot (the wheel would scroll them).
    pub(super) fn slots_overflow(&self, shown: [bool; 6]) -> bool {
        let (slots, buttons) = (self.dock_slots(), self.buttons_with(shown, None));
        self.surfaces
            .iter()
            .filter(|dock| dock.kind() == SurfaceKind::Dock && dock.visible)
            .filter_map(|dock| {
                Some((
                    dock,
                    self.monitors.iter().find(|m| m.device == dock.monitor)?,
                ))
            })
            .any(|(dock, monitor)| {
                let room = monitor.dock_room(self.settings.dock_style).width;
                let fit = buttons.fit_widgets(room, dock.dpi);
                dock::visible_slots(fit, room, dock.dpi, slots) < slots
            })
    }

    fn group_button(hit: Option<Hit>) -> bool {
        hit == Some(Hit::Button(Button::Group))
    }

    /// The widget a hover popup shows: its own tile's, or the one a Group opened.
    pub(super) fn popup_button(&self) -> Option<Button> {
        let popup = self.hover_popup.as_ref()?;
        popup.grouped.or(match popup.hover_hit {
            Some(Hit::Button(button)) => Some(button),
            _ => None,
        })
    }

    /// The dock the group is open on (its strip, or its card's list or widget), while it shows.
    pub(super) fn group_open_dock(&self) -> Option<HWND> {
        self.group_strip
            .as_ref()
            .filter(|strip| !strip.closing())
            .map(|strip| strip.dock)
            .or_else(|| {
                self.hover_popup
                    .as_ref()
                    .filter(|popup| Self::group_button(popup.hover_hit) && !popup.closing())
                    .map(|popup| popup.dock())
            })
    }

    /// The pointer rests on this dock's Group button.
    fn group_hovered(&self, dock: HWND) -> bool {
        let slots = self.dock_slots();
        self.dock_at(dock).is_some_and(|surface| {
            matches!(surface.role, Role::Dock { hover: Some(cell), .. }
                if Self::group_button(dock::cell(surface.dock_buttons, slots, cell)))
        })
    }

    /// Where a grouped widget's card goes: above the open strip, centred on the tile; with no strip, above the
    /// Group button. `None` for a tile that is on the dock itself or not in the group.
    pub(super) fn group_anchor(&self, hwnd: HWND, button: Button) -> Option<(Bounds, i32)> {
        let dock = self.dock_at(hwnd)?;
        let index = button.widget().filter(|&index| index < 5)?;
        if dock.dock_buttons.group.is_none()
            || dock.dock_buttons.on(button)
            || !self.visible_dock_widgets()[index]
        {
            return None;
        }
        if let Some(strip) = self
            .group_strip
            .as_ref()
            .filter(|strip| strip.dock == hwnd && !strip.closing())
        {
            return Some((strip.bounds, strip.centre_of(button)));
        }
        Some((dock.bounds, dock.center_x(Hit::Button(Button::Group))))
    }

    /// The card style's list: a header and one row per grouped tile with its reading.
    pub(super) fn group_rows(&self) -> (Vec<Item>, Vec<String>) {
        let (shown, read) = (self.visible_dock_widgets(), &self.pages.widget_readings);
        let mut rows = vec![(Item::Head, "Readings\t".to_owned())];
        let order = self.settings.dock_buttons.order.map(usize::from);
        for index in order.into_iter().filter(|&index| index < 5 && shown[index]) {
            let button = Button::WIDGETS[index];
            let reading = match button {
                Button::Calendar => format!("{} {}", read.text[index], read.day),
                Button::System => self
                    .pages
                    .system
                    .counters
                    .cpu
                    .map_or_else(String::new, |percent| format!("CPU {percent}%")),
                _ => read.text[index].clone(),
            };
            rows.push((Item::Tile(button), format!("{}\t{reading}", NAMES[index])));
        }
        rows.into_iter().unzip()
    }

    /// Opening the group consumes the hover. Clicking closes it when open (a card of one tile goes back to the list), else opens it,
    /// closing any other dock popup first.
    pub(super) fn open_group(&mut self, hwnd: HWND) {
        self.hover_spot = Some((hwnd.0 as usize, Hit::Button(Button::Group), None));
        let list = self.hover_popup.as_ref().is_some_and(|popup| {
            Self::group_button(popup.hover_hit) && !popup.closing() && popup.dock() == hwnd
        });
        let strip = self
            .group_strip
            .as_ref()
            .is_some_and(|strip| strip.dock == hwnd && !strip.closing());
        let widget = self
            .hover_popup
            .as_ref()
            .is_some_and(|p| p.grouped.is_some());
        if strip || (list && !widget) {
            return self.end_group();
        }
        self.hover_popup = None;
        self.group_strip = None;
        if self.settings.dock_group_card {
            let (items, titles) = self.group_rows();
            self.show_owned_dock_popup(hwnd, Button::Group, items, titles);
        } else {
            self.open_strip(hwnd);
        }
    }

    fn open_strip(&mut self, hwnd: HWND) {
        let Some(dock) = self.dock_at(hwnd) else {
            return;
        };
        let Some(work) = self
            .monitors
            .iter()
            .find(|monitor| monitor.device == dock.monitor)
            .map(|monitor| monitor.work)
        else {
            return;
        };
        let shown = self.visible_dock_widgets();
        let tiles = std::array::from_fn(|index| shown[index]);
        let centre = dock.center_x(Hit::Button(Button::Group));
        let Some((buttons, bounds)) = dock_strip::layout(
            tiles,
            (dock.dock_buttons.rtl, dock.dock_buttons.order),
            (dock.bounds, centre, work, dock.dpi),
        ) else {
            return;
        };
        match Strip::open(
            &self.graphics,
            self.palette,
            hwnd,
            (buttons, bounds, dock.dpi),
        ) {
            Ok(strip) => self.group_strip = Some(strip),
            Err(error) => eprintln!("Dock group: {error}"),
        }
    }

    /// Eases the open group out (a click on its button); it stays out whatever the pointer does.
    fn end_group(&mut self) {
        if let Some(strip) = &mut self.group_strip {
            strip.set_open(false);
        }
        if let Some(popup) = &mut self.hover_popup
            && Self::group_button(popup.hover_hit)
        {
            popup.end();
        }
    }

    /// The group is gone at once: its setting changed, or its button or dock went.
    pub(super) fn close_group(&mut self) {
        self.group_strip = None;
        if self
            .hover_popup
            .as_ref()
            .is_some_and(|popup| Self::group_button(popup.hover_hit))
        {
            self.hover_popup = None;
        }
    }

    /// The pointer reached a strip tile (`press` false) or clicked it: its card opens above the strip, and a click on
    /// Water drinks a glass as on its dock tile.
    fn group_tile(&mut self, hwnd: HWND, button: Button, press: bool) {
        if press && button == Button::Water {
            self.press_widget(dock_menu::WidgetAction::WaterAdd);
        }
        if self.popup_button() != Some(button)
            || self.hover_popup.as_ref().is_some_and(|p| p.closing())
        {
            self.show_widget_popup(hwnd, button);
        }
    }

    /// Mouse messages for the strip's window; a press on another ROQA window (but not on its own card or the Group
    /// button, whose release toggles it) ends the group.
    pub(super) fn group_message(&mut self, message: &MSG) -> bool {
        let Some(strip) = &mut self.group_strip else {
            return false;
        };
        let dock = strip.dock;
        match strip.message(message) {
            dock_strip::Event::Consumed => true,
            dock_strip::Event::Over(button) => {
                self.group_tile(dock, button, false);
                true
            }
            dock_strip::Event::Press(button) => {
                self.group_tile(dock, button, true);
                true
            }
            dock_strip::Event::Ignored => {
                let press = matches!(
                    message.message,
                    WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN
                );
                let own = self
                    .hover_popup
                    .as_ref()
                    .is_some_and(|popup| popup.hwnd() == message.hwnd);
                let button = self
                    .dock_at(message.hwnd)
                    .and_then(|surface| surface.dock_hit(message.lParam, self.dock_slots()));
                if press && !own && !Self::group_button(button) {
                    self.end_group();
                }
                false
            }
        }
    }

    /// One pass: the group's window state, its button's open look, and when it closes (the pointer off its button, the
    /// strip and its card for `dock_strip::LEAVE`). Returns the wait until that.
    pub(super) fn refresh_group(&mut self) -> u32 {
        let now = Instant::now();
        let live = |desktop: &Self, hwnd: HWND| {
            desktop
                .dock_at(hwnd)
                .is_some_and(|dock| dock.visible && dock.dock_buttons.group.is_some())
        };
        let strip_dock = self.group_strip.as_ref().map(|strip| strip.dock);
        let popup_dock = self
            .hover_popup
            .as_ref()
            .filter(|popup| Self::group_button(popup.hover_hit))
            .map(|popup| popup.dock());
        let other_popup = self
            .hover_popup
            .as_ref()
            .is_some_and(|popup| popup.hover_hit.is_some() && !Self::group_button(popup.hover_hit));
        if strip_dock.is_some_and(|dock| !live(self, dock)) || self.menu.is_some() || other_popup {
            self.group_strip = None;
        }
        if popup_dock.is_some_and(|dock| !live(self, dock)) {
            self.hover_popup = None;
        }
        let mut wait = INFINITE;
        if let Some(strip) = &self.group_strip {
            let card = self
                .hover_popup
                .as_ref()
                .is_some_and(|popup| Self::group_button(popup.hover_hit) && popup.under_pointer());
            let alive =
                strip.closing() || strip.under_pointer() || self.group_hovered(strip.dock) || card;
            let gone = strip.gone(now);
            let due = strip.close_at;
            if let Some(strip) = &mut self.group_strip {
                if gone {
                    self.group_strip = None;
                } else if alive {
                    strip.close_at = None;
                } else {
                    let due = due.unwrap_or(now + dock_strip::LEAVE);
                    strip.close_at = Some(due);
                    if now >= due {
                        strip.close_at = None;
                        strip.set_open(false);
                    } else {
                        wait = milliseconds_until(due, now);
                    }
                }
            }
        }
        let open = self.group_open_dock();
        for surface in &mut self.surfaces {
            let on = Some(surface.window.0) == open;
            if (surface.group.target() > 0.5) != on {
                let (time, curve) = if on {
                    (motion::POP_TIME, motion::POP)
                } else {
                    (motion::SETTLE_TIME, motion::SETTLE)
                };
                surface.group.retarget(f32::from(on), time, curve);
                surface.live = true;
            }
        }
        wait
    }

    /// The list card follows its readings (a temperature, a count) while it shows.
    pub(super) fn refresh_group_card(&mut self) {
        if self.hover_popup.as_ref().is_some_and(|popup| {
            Self::group_button(popup.hover_hit) && popup.grouped.is_none() && !popup.ended()
        }) {
            let (items, titles) = self.group_rows();
            if let Some(popup) = &mut self.hover_popup {
                let _ = popup.update_rows(items, titles);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [bool; 6] = [true; 6];

    #[test]
    fn off_leaves_every_tile_on_the_dock() {
        assert_eq!(split_group(ALL, dock::ORDER, false), (ALL, None));
        let some = [true, false, true, false, false, true];
        assert_eq!(split_group(some, dock::ORDER, false), (some, None));
    }

    #[test]
    fn on_takes_the_five_tiles_into_one_button_and_keeps_the_timer() {
        let (dock, group) = split_group(ALL, dock::ORDER, true);
        assert_eq!(dock, [false, false, false, false, false, true]);
        assert_eq!(group, Some(Button::Weather));
        // The button takes the slot of the first ticked tile.
        let (dock, group) =
            split_group([false, false, true, true, false, false], dock::ORDER, true);
        assert_eq!((dock, group), ([false; 6], Some(Button::Calendar)));
    }

    #[test]
    fn with_none_ticked_there_is_no_button_and_the_timer_stays() {
        assert_eq!(
            split_group([false, false, false, false, false, true], dock::ORDER, true),
            ([false, false, false, false, false, true], None)
        );
    }

    #[test]
    fn grouped_tiles_cap_nothing_and_off_caps_as_before() {
        assert_eq!(
            limit_widgets(ALL, dock::ORDER, 2, false),
            [true, true, false, false, false, false]
        );
        assert_eq!(
            limit_widgets(ALL, dock::ORDER, 1, true),
            [true, true, true, true, true, true]
        );
        assert_eq!(limit_widgets(ALL, dock::ORDER, 6, true), ALL);
    }

    #[test]
    fn the_group_button_is_a_dock_cell_with_its_own_hit_in_both_directions() {
        for rtl in [false, true] {
            let (widgets, group) = split_group(ALL, dock::ORDER, true);
            let buttons = Buttons {
                rtl,
                widgets,
                group,
                ..Buttons::default()
            };
            let width = dock::width_px(buttons, 3, 96);
            let (left, size) = dock::span(buttons, width, 96, Hit::Button(Button::Group));
            assert_eq!(size, dock::px(dock::BTN_DIPS, 96));
            assert_eq!(
                dock::hit_at(buttons, left + size / 2, width, 96, 3),
                Some(Hit::Button(Button::Group))
            );
            // The five tiles are gone from the dock; the Timer keeps its own.
            for tile in &Button::WIDGETS[..5] {
                assert_eq!(dock::cell_index(buttons, 3, Hit::Button(*tile)), None);
                assert!(!buttons.on(*tile));
            }
            assert!(buttons.on(Button::Timer));
        }
    }

    #[test]
    fn a_dragged_order_decides_the_places_the_limit_and_the_group() {
        // Water first, then the Timer, then the rest.
        let order = dock::parse_order("3,5,0,1,2,4").expect("an order");
        assert_eq!(
            limit_widgets(ALL, order, 2, false),
            [false, false, false, true, false, true]
        );
        assert_eq!(split_group(ALL, order, true).1, Some(Button::Water));
        let buttons = Buttons {
            widgets: [true; 6],
            order,
            ..Buttons::of([false; 8])
        };
        let width = dock::width_px(buttons, 0, 96);
        let left = |button| dock::span(buttons, width, 96, Hit::Button(button)).0;
        assert!(left(Button::Water) < left(Button::Timer));
        assert!(left(Button::Timer) < left(Button::Weather));
        assert!(left(Button::Calendar) < left(Button::System));
        // A narrow dock drops from the end of that order: System goes first, Water stays.
        let fits = buttons.fit_widgets(width - 1, 96);
        assert!(!fits.on(Button::System) && fits.on(Button::Water));
        for bad in [
            "",
            "0,1,2,3,4",
            "0,1,2,3,4,4",
            "0,1,2,3,4,5,0",
            "a,1,2,3,4,5",
        ] {
            assert_eq!(dock::parse_order(bad), None, "{bad}");
        }
    }

    #[test]
    fn grouped_off_the_layout_is_the_one_the_dock_always_had() {
        let (widgets, group) =
            split_group([true, true, false, true, false, true], dock::ORDER, false);
        let plain = Buttons {
            widgets: [true, true, false, true, false, true],
            ..Buttons::default()
        };
        let split = Buttons {
            widgets,
            group,
            ..Buttons::default()
        };
        assert_eq!(split, plain);
        for dpi in [96, 144] {
            assert_eq!(dock::width_px(split, 4, dpi), dock::width_px(plain, 4, dpi));
        }
    }
}
