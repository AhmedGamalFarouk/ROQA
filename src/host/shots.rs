//! The screenshot pill (design `cook/design/moon-and-screenshot-pill.md`, part 2): shots from the clipboard
//! worker join the stack, the stack takes the notice row when it is free, and a shot is dragged out to an app
//! or the Shelf. One `impl Desktop` block; the methods are `pub(super)` so the host reaches them.

use super::*;
use crate::{shot_os, shots::Shot};
use std::rc::Rc;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_SHIFT;

/// A press on the chip (or on a kept shot on the Shelf) that becomes a drag once the pointer moves.
pub(super) struct ShotPress {
    x: i32,
    y: i32,
    /// The kept shot under the press; `None` is the pill's newest.
    kept: Option<Rc<Shot>>,
    /// Shelf files under the press (from the "Drag all" chip or with Shift, every file); a drag takes them out.
    files: Vec<String>,
    /// The press takes every file: the drop may say what stayed behind.
    all: bool,
}

/// A press becomes a drag once the pointer has gone the dock's drag distance along either axis.
fn past_threshold(from: (i32, i32), to: (i32, i32), dpi: u32) -> bool {
    dock::drag_started(from.0, to.0, dpi) || dock::drag_started(from.1, to.1, dpi)
}

impl Desktop {
    /// The worker's finished shots join the stack (newest first); the next pass shows it when the row is free.
    pub(super) fn take_shots(&mut self) {
        let now = Instant::now();
        let mut added = false;
        for shot in shot_os::take() {
            self.shelf.shots.add(Rc::new(shot), now);
            added = true;
        }
        if added {
            self.request_notches(Repaint::Full, |_| true);
        }
    }
    /// The pill takes a free notice row, or gives it back: the row's owner is told to `Power` so a plain notice
    /// waits for the pill and a held pill keeps the row. True when the pill came or went.
    pub(super) fn sync_shots(&mut self, now: Instant) -> bool {
        let shots = &mut self.shelf.shots;
        let over = shots.over(now);
        let changed = shots.sync(self.power.text().is_none(), now) || over;
        self.power.set_shot(shots.showing().then(|| shots.held()));
        changed
    }
    /// Pointer input on a notch for the pill: hover on the chip, and a press that moves far enough starts a drag
    /// (from the chip, or from a kept shot on the Shelf). Never consumes the message.
    pub(super) fn shot_input(&mut self, notch: usize, message: &MSG) {
        let surface = &self.surfaces[notch];
        let (x, y) = point(message.lParam);
        let now = Instant::now();
        let media = self.pages.track(&self.media).is_some();
        let on_all = take_all(&self.shelf.shelf, self.page(), self.shelf.copied).is_some()
            && layout::on_slot(
                layout::shelf_take_all(surface.dpi),
                surface.bounds.width,
                surface.dpi,
                surface.motion.value(now),
                media,
                x,
                y,
            );
        let on_chip = self.shelf.shots.showing()
            && self.power.text().is_none()
            && layout::shot_chip_at(
                surface.bounds.width,
                surface.dpi,
                surface.motion.value(now),
                media,
                (x, y),
            );
        match message.message {
            WM_MOUSEMOVE => {
                if self.shelf.shots.point(on_chip, now) | self.shelf.shots.point_all(on_all) {
                    self.request_notches(Repaint::Full, |_| true);
                    self.surfaces
                        .iter_mut()
                        .filter(|s| s.kind() == SurfaceKind::Notch)
                        .for_each(|s| s.live = true);
                }
                let dpi = self.surfaces[notch].dpi;
                let moved = self
                    .shot_press
                    .as_ref()
                    .is_some_and(|press| past_threshold((press.x, press.y), (x, y), dpi));
                if message.wParam.0 & MK_LBUTTON == 0 {
                    self.shot_press = None;
                } else if moved && let Some(press) = self.shot_press.take() {
                    if !press.files.is_empty() {
                        self.drag_files(notch, &press.files, press.all);
                        return;
                    }
                    let shot = press
                        .kept
                        .or_else(|| self.shelf.shots.list().first().cloned());
                    if let Some(shot) = shot {
                        self.drag_shot(notch, &shot);
                    }
                }
            }
            WM_LBUTTONDOWN => {
                let entry = self
                    .shelf_slot_at(notch, message.lParam)
                    .and_then(|slot| self.shelf.shelf.absolute(slot))
                    .and_then(|index| self.shelf.shelf.entries().get(index));
                let kept = entry
                    .and_then(|entry| entry.shot.as_ref())
                    .map(|kept| Rc::clone(&kept.0));
                // SAFETY: reads this thread's keyboard state as of the message being handled.
                let shift = unsafe { GetKeyState(VK_SHIFT.0.into()) } < 0;
                // Shift on a capsule is a quiet take-all, like the chip.
                let all = on_all || (shift && entry.is_some() && kept.is_none());
                // A kept shot drags its own way; the chip presses no capsule.
                let pressed = entry
                    .filter(|_| kept.is_none())
                    .map_or("", |e| e.path.as_str());
                let files = self.shelf.shelf.drag_paths(pressed, all);
                self.shot_press =
                    (on_chip || kept.is_some() || !files.is_empty()).then_some(ShotPress {
                        x,
                        y,
                        kept,
                        files,
                        all,
                    });
            }
            WM_LBUTTONUP => self.shot_press = None,
            WM_MOUSELEAVE => {
                if self.shelf.shots.point(false, now) | self.shelf.shots.point_all(false) {
                    self.request_notches(Repaint::Full, |_| true);
                }
            }
            _ => {}
        }
    }
    /// Drags `shot` out in the system's drag loop. The page shows the Shelf first, painted at rest, since no frame
    /// runs inside the loop. A drop on the Shelf keeps the shot there; a drop anywhere takes it off the pill.
    fn drag_shot(&mut self, notch: usize, shot: &Rc<Shot>) {
        let now = Instant::now();
        let from_pill = self.shelf.shots.list().iter().any(|s| Rc::ptr_eq(s, shot));
        let shelf_on = self.pages.tabs.on(Tab::Shelf);
        self.shelf.shots.dragging = from_pill;
        self.shelf.shots.hold(true, now);
        self.power
            .set_shot(self.shelf.shots.showing().then_some(true));
        if shelf_on {
            self.shelf.copied = false;
            self.select_tab(Tab::Shelf);
        }
        // Two paints: the first starts the page switch, the second shows where it lands.
        for _ in 0..2 {
            self.request_notches(Repaint::Full, |_| true);
            let painted = self.paint_requested();
            self.recover(painted, "Shot drag paint");
            for surface in &mut self.surfaces {
                surface.page_fx = Tween::rest(1.0);
                surface.page_from = None;
            }
        }
        let (hwnd, dpi) = (self.surfaces[notch].window.0, self.surfaces[notch].dpi);
        let dropped = shot_os::drag(hwnd, shot, dpi);
        let mut kept = false;
        self.drops.events.borrow_mut().retain(|event| match event {
            DropEvent::Shot(id) if *id == shot.id => {
                kept = true;
                false
            }
            _ => true,
        });
        let now = Instant::now();
        self.shelf.shots.dragging = false;
        self.shelf.shots.point(false, now);
        self.shelf.shots.hold(false, now);
        match dropped {
            Ok(true) if kept && !shelf_on => {}
            Ok(true) => {
                if kept {
                    self.shelf.shelf.add_shot(Rc::clone(shot));
                }
                if from_pill {
                    self.shelf.shots.remove(shot.id);
                }
            }
            Ok(false) => {}
            Err(error) => {
                eprintln!("Shot drag: {error}");
                self.show_notice("Couldn't drag that.".into(), now);
            }
        }
        self.request_notches(Repaint::Full, |_| true);
    }
    /// Drags shelf files out in the system's drag loop; the Shelf keeps them. No frame runs inside the loop, so
    /// the notch stays open as painted until it ends: a take-all paints first with its files dimmed. After a drop
    /// that left screenshots or missing files behind, one plain notice says so.
    fn drag_files(&mut self, notch: usize, files: &[String], all: bool) {
        if all {
            self.shelf.shots.all_dragging = true;
            self.request_notches(Repaint::Full, |_| true);
            let painted = self.paint_requested();
            self.recover(painted, "Shelf drag paint");
        }
        let (hwnd, dpi) = (self.surfaces[notch].window.0, self.surfaces[notch].dpi);
        let label = match files {
            [one] => one.rsplit('\\').next().unwrap_or(one).to_owned(),
            _ => format!("{} files", files.len()),
        };
        let body = &self.palette.body;
        let colours = ((body.0, body.1, body.2), self.palette.ink);
        self.drops.own.set(true);
        let dropped = shot_os::drag_files(hwnd, files, &label, dpi, colours);
        self.drops.own.set(false);
        self.shelf.shots.all_dragging = false;
        let now = Instant::now();
        match dropped {
            Ok(true) if all => {
                if let Some(text) = shelf::left_out_notice(self.shelf.shelf.left_out()) {
                    self.show_notice(text, now);
                }
            }
            Ok(_) => {}
            Err(error) => {
                eprintln!("Shelf drag: {error}");
                self.show_notice("Couldn't drag that.".into(), now);
            }
        }
        self.request_notches(Repaint::Full, |_| true);
    }
}

/// What the chip draws this frame: the newest shot and the one under it, while the pill holds the row.
pub(super) fn scene(
    shots: &crate::shots::Shots,
    on: bool,
    now: Instant,
) -> Option<crate::graphics::ShotScene<'_>> {
    let list = shots.list();
    list.first()
        .filter(|_| on)
        .map(|top| crate::graphics::ShotScene {
            top: (top.id, &top.thumb),
            under: list.get(1).map(|shot| (shot.id, &shot.thumb)),
            count: list.len(),
            land: shots.land.value(now),
            hover: shots.hover.value(now),
            dragging: shots.dragging,
        })
}

/// The Files view's "Drag all N" chip, shown while 2 or more files can travel (never on Copied).
pub(super) fn take_all(shelf: &shelf::Shelf, page: Tab, copied: bool) -> Option<usize> {
    let count = shelf.travel_count();
    (shelf_rows_live(page, copied) && count >= 2).then_some(count)
}

/// What the chip draws this frame.
pub(super) fn all_scene(
    view: (&shelf::Shelf, &crate::shots::Shots),
    page: Tab,
    copied: bool,
    now: Instant,
) -> Option<crate::graphics::ShelfAll> {
    let (shelf, shots) = view;
    take_all(shelf, page, copied).map(|count| crate::graphics::ShelfAll {
        count,
        hover: shots.all.value(now),
        dragging: shots.all_dragging,
    })
}

/// Shelf file rows take presses only on the Files view; Copied clips sit over the same slots and copy on click,
/// so a press there arms no file or shot drag (the chip drag does not use the rows).
pub(super) fn shelf_rows_live(page: Tab, copied: bool) -> bool {
    page == Tab::Shelf && !copied
}

#[cfg(test)]
mod tests {
    use super::{Tab, past_threshold, shelf_rows_live};

    #[test]
    fn shelf_rows_take_presses_only_on_the_files_view() {
        assert!(shelf_rows_live(Tab::Shelf, false));
        assert!(
            !shelf_rows_live(Tab::Shelf, true),
            "Copied rows arm no drag"
        );
        assert!(!shelf_rows_live(Tab::Media, false));
    }

    #[test]
    fn a_press_drags_only_past_the_threshold_on_either_axis() {
        assert!(
            !past_threshold((10, 10), (15, 5), 96),
            "a jitter is still a click"
        );
        assert!(past_threshold((10, 10), (16, 10), 96));
        assert!(past_threshold((10, 10), (10, 4), 96));
        assert!(
            !past_threshold((10, 10), (20, 10), 192),
            "the distance scales with dpi"
        );
    }
}
