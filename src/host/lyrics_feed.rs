//! Synced lyrics' host half (`lyrics.rs`): one pass follows the shown track, takes a finished lookup and asks for
//! the next line's wake. Off (or with the Media tab off, or nothing playing) it drops everything and asks for none.

use super::*;

impl Desktop {
    /// The wait until the next line change; `INFINITE` while off, paused or not shown.
    pub(super) fn refresh_lyrics(&mut self) -> u32 {
        let now = Instant::now();
        let on = self.settings.lyrics && self.pages.tabs.on(Tab::Media);
        let media_page = self.page() == Tab::Media;
        // A media pill, or the open panel on the Media page; never a slim strip or a hidden notch.
        let visible = self.surfaces.iter().any(|s| {
            s.visible
                && s.kind() == SurfaceKind::Notch
                && s.slim(now) == 0.0
                && (media_page || !s.expanded())
        });
        let changed = match self.pages.track(&self.media).filter(|_| on) {
            Some(track) => self
                .pages
                .lyrics
                .tick(track, media::now_ticks(), visible, now),
            None => {
                let shown = self.pages.lyrics.band.target() > 0.0;
                self.pages.lyrics.clear(!self.settings.lyrics);
                shown
            }
        };
        if changed {
            // The slide and the band's growth draw frames (`Lyrics::running`); one paint covers a snap.
            for notch in &mut self.surfaces {
                if notch.visible && notch.kind() == SurfaceKind::Notch {
                    notch.live = true;
                }
            }
        }
        self.pages
            .lyrics
            .due()
            .map_or(INFINITE, |due| milliseconds_until(due, now))
    }
}
