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
    /// A click on the Copied list: Pause, Clear, a remove cross, "More" or a clip, which goes back on the clipboard.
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
            _ => self.change_clips(|clips| {
                clips.next_page();
                true
            }),
        }
        true
    }
    /// The Copied list's clip, its remove cross or the pager at a window point.
    pub(super) fn clip_at(&self, notch: usize, (x, y): (i32, i32)) -> Option<Pressed> {
        if !self.shelf.copied {
            return None;
        }
        let surface = &self.surfaces[notch];
        let (width, dpi) = (surface.bounds.width, surface.dpi);
        let progress = surface.motion.value(Instant::now());
        let live = self.pages.track(&self.media).is_some();
        clip_pressed(
            &self.shelf.clips,
            layout::shelf_remove_at(width, dpi, progress, false, x, y),
            layout::shelf_at(width, dpi, progress, live, false, x, y),
        )
    }
}

/// What the slot under a point holds: the clip whose cross is in slot `cross`, else the clip or the pager in `slot`.
fn clip_pressed(clips: &Clips, cross: Option<usize>, slot: Option<usize>) -> Option<Pressed> {
    let clip = |slot: Option<usize>, remove| {
        let clip = clips.visible().get(slot?)?;
        Some(Pressed::Clip {
            text: clip.text.clone(),
            remove,
        })
    };
    clip(cross, true).or_else(|| clip(slot, false)).or_else(|| {
        (slot == Some(clipboard::VISIBLE - 1) && clips.has_more()).then_some(Pressed::More)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let pager = clipboard::VISIBLE - 1;
        assert!(clip_pressed(&clips, None, Some(pager)) == Some(Pressed::More));
        assert!(clip_pressed(&Clips::default(), Some(0), Some(0)).is_none());
    }
}
