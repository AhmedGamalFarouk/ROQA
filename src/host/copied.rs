//! The Shelf's Copied list on the host: capture from the clipboard, Pause/Resume, Clear and clicks. Memory only:
//! clip text is never written to disk or logged.

use super::{notch_clicks::Pressed, *};

impl Desktop {
    /// The texts the clipboard worker read join the Copied list, unless capture was paused meanwhile. Contents are
    /// never logged.
    pub(super) fn take_clips(&mut self) {
        for text in clipboard_os::take() {
            if self.settings.clipboard {
                self.change_clips(|clips| clips.add(&text));
            }
        }
    }
    /// One edit of the Copied list (memory only, never written to disk): a real change repaints an open panel.
    fn change_clips(&mut self, edit: impl FnOnce(&mut Clips) -> bool) {
        if edit(&mut self.shelf.clips) {
            self.request_notches(Repaint::Full, Surface::expanded);
        }
    }
    /// Files | Copied: which list the Shelf page shows.
    pub(super) fn set_copied(&mut self, copied: bool) {
        if self.shelf.copied != copied {
            self.shelf.copied = copied;
            self.request_notches(Repaint::Full, Surface::expanded);
        }
    }
    /// The Copied header's Pause/Resume: flips `settings.clipboard`, the Settings switch's own flag, saved the same way.
    fn toggle_copying(&mut self) {
        self.preferences.changed();
        self.settings.clipboard = !self.settings.clipboard;
        self.store.settings = self.settings.clone();
        self.pending.mark(Instant::now());
        self.pages.clips_paused = !self.settings.clipboard;
        if let Some(window) = &mut self.settings_window {
            window.set_clipboard(self.settings.clipboard);
        }
        self.request_notches(Repaint::Full, Surface::expanded);
    }
    /// A click on the Copied list: Pause, Clear, a remove cross or a clip, which goes back on the clipboard.
    pub(super) fn click_clips(&mut self, notch: usize, (x, y): (i32, i32)) -> bool {
        let surface = &self.surfaces[notch];
        let (width, dpi, hwnd) = (surface.bounds.width, surface.dpi, surface.window.0);
        let progress = surface.motion.value(Instant::now());
        let live = self.pages.track(&self.media).is_some();
        let clips = &self.shelf.clips;
        if layout::copied_button_at(width, dpi, progress, live, (x, y), true) {
            self.toggle_copying();
            return true;
        }
        if !clips.is_empty() && layout::copied_button_at(width, dpi, progress, live, (x, y), false)
        {
            self.change_clips(Clips::clear);
            self.show_notice(
                "Cleared here. Windows keeps its own.".into(),
                Instant::now(),
            );
            return true;
        }
        let Some(over) = self.clip_at(notch, (x, y)) else {
            return false;
        };
        if self.surfaces[notch].pressed.take().as_ref() != Some(&over) {
            return true; // a copy moved the rows since the press
        }
        match over {
            Pressed::Clip { text, remove: true } => self.change_clips(|clips| clips.remove(&text)),
            Pressed::Clip { text, .. } => {
                let cut = clips
                    .items()
                    .iter()
                    .any(|clip| clip.text == text && clip.cut);
                if !clipboard_os::write(hwnd, &text) {
                    self.show_notice("Couldn't copy.".into(), Instant::now());
                } else if cut {
                    self.show_notice("Only the start was kept.".into(), Instant::now());
                }
            }
            _ => {}
        }
        true
    }
    /// The Shelf page's list moves by `by` rows. False when every row already shows (or another page does); at an end a
    /// longer list just stays, so the wheel never leaves the page by surprise.
    pub(super) fn scroll_list(&mut self, by: i32) -> bool {
        if self.page() != Tab::Shelf || self.shelf.count() <= layout::ROWS_SHOWN {
            return false;
        }
        let moved = if self.shelf.copied {
            self.shelf.clips.scroll(by)
        } else {
            self.shelf.shelf.scroll(by)
        };
        if moved {
            self.request_notches(Repaint::Full, Surface::expanded);
        }
        true
    }
    /// The Copied list's clip or its remove cross at a window point.
    pub(super) fn clip_at(&self, notch: usize, (x, y): (i32, i32)) -> Option<Pressed> {
        if !self.shelf.copied {
            return None;
        }
        let surface = &self.surfaces[notch];
        let (width, dpi) = (surface.bounds.width, surface.dpi);
        let progress = surface.motion.value(Instant::now());
        let live = self.pages.track(&self.media).is_some();
        let clips = &self.shelf.clips;
        clip_pressed(
            clips,
            layout::list_remove_at(width, dpi, progress, live, false, (x, y)),
            layout::list_at(width, dpi, progress, live, clips.items().len(), (x, y)),
        )
    }
}

/// What the slot under a point holds: the clip whose cross is in slot `cross`, else the clip in `slot`.
fn clip_pressed(clips: &Clips, cross: Option<usize>, slot: Option<usize>) -> Option<Pressed> {
    let clip = |slot: Option<usize>, remove| {
        let clip = clips.visible().get(slot?)?;
        Some(Pressed::Clip {
            text: clip.text.clone(),
            remove,
        })
    };
    clip(cross, true).or_else(|| clip(slot, false))
}

/// The list row that is filled and shows its tools: the keyboard's while the ring is in the page, else the pointer's.
pub(super) fn lit_row(
    ring: Option<Ring>,
    pointed: Option<usize>,
    count: usize,
    dpi: u32,
) -> Option<usize> {
    match ring {
        Some(Ring::Body(at)) => {
            (0..layout::ROWS_SHOWN).find(|&slot| layout::list_row(slot, count, dpi) == at)
        }
        Some(Ring::Rail(_)) => None,
        None => pointed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keyboard_lights_its_own_row_and_the_pointer_lights_one_without_it() {
        let row = |slot| Some(Ring::Body(layout::list_row(slot, 12, 96)));
        assert_eq!(lit_row(row(2), Some(4), 12, 96), Some(2));
        assert_eq!(lit_row(Some(Ring::Rail(0)), Some(4), 12, 96), None);
        assert_eq!(lit_row(None, Some(4), 12, 96), Some(4));
        let tool = Some(Ring::Body(layout::shelf_action(96, false)));
        assert_eq!(lit_row(tool, Some(4), 12, 96), None);
    }

    #[test]
    fn a_copy_that_arrives_mid_click_leaves_the_other_clips_alone() {
        let mut clips = Clips::default();
        clips.add("B");
        clips.add("A");
        let pressed = clip_pressed(&clips, Some(0), Some(0));
        assert!(
            pressed
                == Some(Pressed::Clip {
                    text: "A".into(),
                    remove: true
                })
        );
        assert!(clip_pressed(&clips, None, Some(0)) != pressed, "its text");
        clips.add("C");
        assert!(
            clip_pressed(&clips, Some(0), Some(0)) != pressed,
            "C took the slot: the release does nothing"
        );
        assert!(
            clip_pressed(&clips, Some(1), Some(1)) == pressed,
            "the press follows its clip"
        );
        assert!(clip_pressed(&Clips::default(), Some(0), Some(0)).is_none());
    }
}
