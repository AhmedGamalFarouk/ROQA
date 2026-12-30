//! The notch's tabs and the dock's readings as tiles in their order (`design/two-dots`). The tiles are the
//! switches themselves, laid side by side: a click or Space turns one on or off, and a drag, or Ctrl and an arrow,
//! moves it.

use super::*;
use crate::tabs::Tab;
use std::cell::Cell;
use windows::Win32::{
    UI::Input::KeyboardAndMouse::{GetCapture, ReleaseCapture},
    UI::Shell::{DefSubclassProc, SetWindowSubclass},
};

/// Posted by a dragged tile to the dialog: `wParam` is its id, `lParam` the place it was dropped at.
pub(super) const MOVE: u32 = WM_APP + 70;

/// DIPs: a tile's height, the space between two, and the narrowest a tile gets before the strip takes two rows.
const TILE: i32 = 92;
const GAP: i32 = 6;
const NARROW: i32 = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Strip {
    Tabs,
    Readings,
}

/// The strip the control `id` is a tile of.
pub(super) fn of(id: usize) -> Option<Strip> {
    // Limits is the dock's, and Now is always there and always first.
    let fixed = [Tab::Limits, Tab::Now].map(|tab| TAB + tab.index());
    if (TAB..TAB + 8).contains(&id) && !fixed.contains(&id) {
        Some(Strip::Tabs)
    } else if (WIDGET_FIRST..WIDGET_FIRST + 6).contains(&id) {
        Some(Strip::Readings)
    } else {
        None
    }
}

/// The strip's controls in the order the user has them.
pub(super) fn ids(strip: Strip, settings: &Settings) -> Vec<usize> {
    match strip {
        Strip::Tabs => settings.page_order[1..]
            .iter()
            .map(|tab| TAB + tab.index())
            .collect(),
        Strip::Readings => settings
            .dock_buttons
            .order
            .iter()
            .map(|&index| WIDGET_FIRST + usize::from(index))
            .collect(),
    }
}

/// Moves the item at `from` to `to`, the ones between closing up.
fn shift<T>(items: &mut [T], from: usize, to: usize) {
    if from < to {
        items[from..=to].rotate_left(1);
    } else {
        items[to..=from].rotate_right(1);
    }
}

/// Moves tile `id` to place `to` (clamped to the strip); `false` when nothing changes.
pub(super) fn moved(settings: &mut Settings, id: usize, to: usize) -> bool {
    let Some(strip) = of(id) else {
        return false;
    };
    let now = ids(strip, settings);
    let to = to.min(now.len().saturating_sub(1));
    let Some(from) = now.iter().position(|&i| i == id).filter(|&from| from != to) else {
        return false;
    };
    match strip {
        Strip::Tabs => shift(&mut settings.page_order[1..], from, to),
        Strip::Readings => shift(&mut settings.dock_buttons.order, from, to),
    }
    true
}

/// Where `count` tiles sit between `left` and `right` from `y`: one row, or two when a tile would be too narrow.
pub(super) fn slots(count: usize, (left, right): (i32, i32), y: i32, scale: f64) -> Vec<RECT> {
    let px = |v: i32| (f64::from(v) * scale).round() as i32;
    let (gap, tall) = (px(GAP), px(TILE));
    let across = |columns: i32| (right - left - gap * (columns - 1)) / columns.max(1);
    let all = count as i32;
    let columns = if across(all) < px(NARROW) {
        (all + 1) / 2
    } else {
        all
    };
    let width = across(columns);
    (0..all)
        .map(|index| {
            let (column, row) = (index % columns.max(1), index / columns.max(1));
            let x = left + column * (width + gap);
            let top = y + row * (tall + gap);
            RECT {
                left: x,
                top,
                right: x + width,
                bottom: top + tall,
            }
        })
        .collect()
}

/// The place whose middle is nearest to (`x`, `y`).
fn nearest(places: &[RECT], x: i32, y: i32) -> usize {
    let away = |r: &RECT| {
        let (dx, dy) = ((r.left + r.right) / 2 - x, (r.top + r.bottom) / 2 - y);
        i64::from(dx).pow(2) + i64::from(dy).pow(2)
    };
    (0..places.len())
        .min_by_key(|&index| away(&places[index]))
        .unwrap_or(0)
}

/// A press on a tile: where it was (screen pixels), where the tile stood (its parent's) and whether it is a drag.
#[derive(Clone, Copy)]
struct Press {
    window: isize,
    at: (i32, i32),
    stood: (i32, i32),
    dragging: bool,
}

thread_local! {
    static PRESS: Cell<Option<Press>> = const { Cell::new(None) };
}

pub(super) fn subclass(tile: HWND) {
    // SAFETY: our own live control; the subclass lasts exactly as long as the window.
    unsafe {
        let _ = SetWindowSubclass(tile, Some(tile_proc), 2, 0);
    }
}

/// Whether tile `tile` is being dragged, for its paint.
pub(super) fn dragged(tile: HWND) -> bool {
    PRESS
        .get()
        .is_some_and(|press| press.dragging && press.window == tile.0 as isize)
}

fn cursor() -> (i32, i32) {
    let mut at = windows::Win32::Foundation::POINT::default();
    // SAFETY: writes the pointer's place into a local.
    let _ = unsafe { GetCursorPos(&mut at) };
    (at.x, at.y)
}

/// `rect` of window `of` in its parent's client pixels.
fn in_parent(window: HWND) -> RECT {
    let mut r = RECT::default();
    // SAFETY: rectangle queries on our own live child and its parent.
    unsafe {
        let _ = GetWindowRect(window, &mut r);
        if let Ok(parent) = GetParent(window) {
            let mut corners = [
                windows::Win32::Foundation::POINT {
                    x: r.left,
                    y: r.top,
                },
                windows::Win32::Foundation::POINT {
                    x: r.right,
                    y: r.bottom,
                },
            ];
            MapWindowPoints(None, Some(parent), &mut corners);
            // A mirrored parent swaps the corners.
            r = RECT {
                left: corners[0].x.min(corners[1].x),
                top: corners[0].y,
                right: corners[0].x.max(corners[1].x),
                bottom: corners[1].y,
            };
        }
    }
    r
}

fn post(tile: HWND, id: usize, to: usize) {
    // SAFETY: our own child's dialog receives two scalars.
    unsafe {
        let dialog = GetAncestor(tile, GA_ROOT);
        let _ = PostMessageW(Some(dialog), MOVE, WPARAM(id), LPARAM(to as isize));
    }
}

/// Where the dragged tile `tile` would land: the strip's places are its sibling tiles', with `stood` for its own.
fn landing(tile: HWND, press: Press) -> (usize, usize) {
    // SAFETY: scalar queries of our own live children.
    let (id, parent) = unsafe { (GetDlgCtrlID(tile) as usize, GetParent(tile)) };
    let Ok(parent) = parent else {
        return (id, 0);
    };
    let here = in_parent(tile);
    let (width, height) = (here.right - here.left, here.bottom - here.top);
    let mut places: Vec<RECT> = (TAB..TAB + 8)
        .chain(WIDGET_FIRST..WIDGET_FIRST + 6)
        .filter(|&other| other != id && of(other) == of(id))
        // SAFETY: a lookup among our own page's children.
        .filter_map(|other| unsafe { GetDlgItem(Some(parent), other as i32) }.ok())
        .map(in_parent)
        .collect();
    places.push(RECT {
        left: press.stood.0,
        top: press.stood.1,
        right: press.stood.0 + width,
        bottom: press.stood.1 + height,
    });
    places.sort_by_key(|r| (r.top, r.left));
    let (x, y) = ((here.left + here.right) / 2, (here.top + here.bottom) / 2);
    (id, nearest(&places, x, y))
}

unsafe extern "system" fn tile_proc(
    tile: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    let ours = PRESS.get().filter(|press| press.window == tile.0 as isize);
    match message {
        WM_LBUTTONDOWN => {
            let r = in_parent(tile);
            PRESS.set(Some(Press {
                window: tile.0 as isize,
                at: cursor(),
                stood: (r.left, r.top),
                dragging: false,
            }));
        }
        WM_MOUSEMOVE => {
            // SAFETY: a scalar query of this thread's capture.
            if let Some(mut press) = ours.filter(|_| unsafe { GetCapture() } == tile) {
                let (x, y) = cursor();
                let (dx, dy) = (x - press.at.0, y - press.at.1);
                // SAFETY: a scalar system metric.
                #[expect(
                    clippy::disallowed_methods,
                    reason = "the drag threshold, not a monitor's size"
                )]
                let slop = unsafe { GetSystemMetrics(SM_CXDRAG) }.max(4);
                if press.dragging || dx.abs() > slop || dy.abs() > slop {
                    press.dragging = true;
                    PRESS.set(Some(press));
                    // A mirrored page counts from its right edge.
                    // SAFETY: a style query of the tile's live parent.
                    let mirrored = unsafe {
                        GetParent(tile).is_ok_and(|parent| {
                            GetWindowLongPtrW(parent, GWL_EXSTYLE) as u32 & WS_EX_LAYOUTRTL.0 != 0
                        })
                    };
                    let across = if mirrored { -dx } else { dx };
                    // SAFETY: moves our own child above its siblings; the drop lays the page out again.
                    unsafe {
                        let _ = SetWindowPos(
                            tile,
                            Some(HWND_TOP),
                            press.stood.0 + across,
                            press.stood.1 + dy,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOACTIVATE,
                        );
                        let _ = InvalidateRect(Some(tile), None, false);
                    }
                    return LRESULT(0);
                }
            }
        }
        WM_LBUTTONUP => {
            if let Some(press) = ours.filter(|press| press.dragging) {
                PRESS.set(None);
                let (id, to) = landing(tile, press);
                // The button sees its capture go, not a click: the switch does not turn.
                // SAFETY: releases this thread's own capture.
                let _ = unsafe { ReleaseCapture() };
                post(tile, id, to);
                return LRESULT(0);
            }
            PRESS.set(None);
        }
        WM_CAPTURECHANGED => {
            // Taken away mid-drag: the tile goes back.
            if ours.is_some_and(|press| press.dragging) {
                PRESS.set(None);
                // SAFETY: a scalar query of this live child.
                post(tile, unsafe { GetDlgCtrlID(tile) } as usize, usize::MAX);
            }
        }
        _ => {}
    }
    // SAFETY: the control's own procedure with the same arguments.
    unsafe { DefSubclassProc(tile, message, wparam, lparam) }
}

impl SettingsWindow {
    /// Tile `id` to place `to` in its strip; `usize::MAX` only lays the strip out again (a drag that was lost).
    pub(super) fn move_tile(&mut self, id: usize, to: usize) -> Result<()> {
        self.commit()?;
        if to != usize::MAX && moved(&mut self.current, id, to) {
            self.change = Some(self.current.clone());
            if let Some(strip) = of(id) {
                let now = ids(strip, &self.current);
                let at = now.iter().position(|&i| i == id).unwrap_or(0);
                let name = text(self.h(id), 64);
                self.say(&format!("{name} moved to {} of {}.", at + 1, now.len()))?;
            }
        }
        self.layout()
    }

    /// Ctrl and an arrow on tile `id`: one place towards the strip's end (`later`) or its start.
    pub(super) fn nudge_tile(&mut self, id: usize, later: bool) -> Result<()> {
        let Some(strip) = of(id) else {
            return Ok(());
        };
        let Some(at) = ids(strip, &self.current).iter().position(|&i| i == id) else {
            return Ok(());
        };
        let to = if later { at + 1 } else { at.saturating_sub(1) };
        self.move_tile(id, to)
    }

    /// Lays `strip`'s tiles from `y` in their order, which is also the order Tab visits them, after `previous`.
    pub(super) fn place_strip(
        &self,
        strip: Strip,
        (sides, y, scale): ((i32, i32), i32, f64),
        mut previous: HWND,
    ) -> Result<i32> {
        let order = ids(strip, &self.current);
        let places = slots(order.len(), sides, y, scale);
        for (id, at) in order.into_iter().zip(&places) {
            let Some(item) = self.items.iter().find(|item| item.id == id) else {
                continue;
            };
            // SAFETY: our own live sibling controls.
            unsafe {
                SetWindowPos(
                    item.h,
                    Some(previous),
                    at.left,
                    at.top,
                    at.right - at.left,
                    at.bottom - at.top,
                    SWP_NOACTIVATE | SWP_NOCOPYBITS,
                )?;
                if !item.cap.0.is_null() {
                    SetWindowPos(item.cap, None, 0, 0, 0, 0, SWP_NOZORDER | SWP_NOACTIVATE)?;
                }
            }
            item.row.set((at.top, at.bottom));
            previous = item.h;
        }
        Ok(places.last().map_or(0, |last| last.bottom - y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tile_moves_to_a_place_and_the_others_close_up() {
        let mut settings = Settings::default();
        let start = ids(Strip::Tabs, &settings);
        assert!(moved(&mut settings, TAB, 2), "Media to the third place");
        assert_eq!(
            ids(Strip::Tabs, &settings)[..3],
            [start[1], start[2], start[0]]
        );
        assert!(moved(&mut settings, TAB, 0) && ids(Strip::Tabs, &settings) == start);
        assert!(!moved(&mut settings, TAB, 0), "already there");
        assert!(moved(&mut settings, WIDGET_FIRST + 5, 0), "the Timer first");
        assert_eq!(settings.dock_buttons.order, [5, 0, 1, 2, 3, 4]);
        assert!(
            moved(&mut settings, WIDGET_FIRST + 5, 99),
            "past the end is the end"
        );
        assert_eq!(settings.dock_buttons.order, crate::dock::ORDER);
        assert!(!moved(&mut settings, DOCK, 1), "not a tile");
    }

    #[test]
    fn tiles_share_the_width_and_wrap_when_narrow() {
        let wide = slots(7, (0, 600), 0, 1.0);
        assert!(wide.iter().all(|r| r.top == 0) && wide[6].right <= 600);
        let narrow = slots(7, (0, 300), 0, 1.0);
        assert_eq!(narrow.iter().filter(|r| r.top == 0).count(), 4);
        assert!(narrow.iter().all(|r| r.right <= 300));
        assert_eq!(nearest(&wide, wide[3].left + 1, 40), 3);
        assert_eq!(nearest(&narrow, 0, 500), 4, "the second row's first");
    }

    #[test]
    fn a_dragged_or_keyed_tile_saves_the_order_and_tab_visits_it_there() {
        let mut window = window_tests::sample(880, 900);
        window.move_tile(TAB, 1).expect("moves");
        let change = window.take_change().expect("saved");
        assert_eq!(change.page_order[..3], [Tab::Now, Tab::Weather, Tab::Media]);
        window.nudge_tile(TAB, false).expect("moves back");
        assert_eq!(
            window.take_change().expect("saved").page_order[1],
            Tab::Media
        );
        window
            .show_page(
                PAGES
                    .iter()
                    .position(|p| {
                        p.cards
                            .iter()
                            .any(|c| c.rows.iter().any(|r| r.id == WIDGET_FIRST))
                    })
                    .expect("a page holds it"),
            )
            .expect("the readings page");
        window.move_tile(WIDGET_FIRST + 3, 0).expect("Water first");
        assert_eq!(window.current.dock_buttons.order[0], 3);
        // SAFETY: a z-order query among the test window's own children.
        let next = unsafe { GetWindow(window.h(WIDGET_FIRST + 3), GW_HWNDNEXT) };
        assert_eq!(next.ok(), Some(window.h(WIDGET_FIRST)));
    }
}
