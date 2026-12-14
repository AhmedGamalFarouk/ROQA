//! The Shelf's Copied list on the host: capture from the clipboard, Pause/Resume, Clear and clicks. Memory only:
//! clip text is never written to disk or logged.

use super::*;

impl Desktop {
    /// The clipboard changed: keep its text on the Copied list when capture is on. Contents are never logged.
    pub(super) fn capture_clip(&mut self) {
        let hwnd = self
            .surfaces
            .iter()
            .find(|s| s.kind() == SurfaceKind::Notch)
            .map(|s| s.window.0);
        if self.settings.clipboard
            && let Some(hwnd) = hwnd
        {
            match clipboard_os::read(hwnd) {
                clipboard_os::Read::Text(text) => self.change_clips(|clips| clips.add(&text)),
                clipboard_os::Read::Nothing => {}
                clipboard_os::Read::Busy => native_window::clip_again(),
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
        if let Some(at) = layout::shelf_remove_at(width, dpi, progress, false, x, y)
            .and_then(|slot| clips.absolute(slot))
        {
            self.change_clips(|clips| clips.remove(at));
            return true;
        }
        let Some(slot) =
            layout::shelf_at(width, dpi, progress, live, false, x, y).filter(|&slot| {
                slot < clips.slot_count()
                    && (clips.absolute(slot).is_some()
                        || (slot == clipboard::VISIBLE - 1 && clips.has_more()))
            })
        else {
            return false;
        };
        match clips.absolute(slot) {
            Some(at) => {
                let clip = &clips.items()[at];
                if !clipboard_os::write(hwnd, &clip.text) {
                    self.show_notice("Couldn't copy.".into(), Instant::now());
                } else if clip.cut {
                    self.show_notice("Only the start was kept.".into(), Instant::now());
                }
            }
            None => self.change_clips(|clips| {
                clips.next_page();
                true
            }),
        }
        true
    }
}
