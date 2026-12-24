//! The Iftar sound list of the Ramadan card: "Same as prayer sound", silent, then the files the prayer sound
//! lists too (`SettingsWindow::sounds`). No Browse or Test row of its own.

use super::*;

impl SettingsWindow {
    /// Fills the Iftar sound list; a chosen file that is elsewhere is listed too.
    pub(super) fn fill_isound(&mut self, setting: &str) {
        if !matches!(setting, "" | SILENT) && !self.sounds.iter().any(|s| s == setting) {
            self.sounds.push(setting.to_owned());
        }
        let combo = self.h(ISOUND);
        // SAFETY: our own combo box.
        unsafe {
            SendMessageW(combo, CB_RESETCONTENT, None, None);
        }
        add_row(combo, "Same as prayer sound");
        add_row(combo, "None (silent)");
        for sound in &self.sounds {
            let label = prayer_tab::label(sound);
            add_row(
                combo,
                &if prayer_tab::missing(sound) {
                    format!("{label} (file missing)")
                } else {
                    label.into_owned()
                },
            );
        }
    }

    /// The prayer sound list grew (a browsed file): the Iftar list follows and keeps its own choice.
    pub(super) fn refresh_isound(&mut self) {
        let own = self.current.iftar_sound.clone();
        self.fill_isound(&own);
        select(self.h(ISOUND), Some(isound_row(&self.sounds, &own)));
    }

    /// The list row of a stored Iftar sound: 0 the prayer sound, 1 silent, then the files.
    pub(super) fn isound_row(&self, setting: &str) -> usize {
        isound_row(&self.sounds, setting)
    }

    /// Stores the row picked in the Iftar sound list.
    pub(super) fn pick_isound(&self, slot: &mut String, row: Option<usize>) {
        pick_isound(&self.sounds, slot, row);
    }
}

pub(super) fn isound_row(sounds: &[String], setting: &str) -> usize {
    match setting {
        "" => 0,
        SILENT => 1,
        path => sounds.iter().position(|s| s == path).map_or(0, |i| i + 2),
    }
}

pub(super) fn pick_isound(sounds: &[String], slot: &mut String, row: Option<usize>) {
    match row {
        Some(0) => slot.clear(),
        Some(1) => *slot = SILENT.to_owned(),
        Some(n) => {
            if let Some(path) = sounds.get(n - 2) {
                path.clone_into(slot);
            }
        }
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_iftar_list_follows_a_grown_sound_list_and_keeps_its_choice() {
        let mut sounds = vec!["a.mp3".to_owned()];
        let mut slot = "a.mp3".to_owned();
        assert_eq!(isound_row(&sounds, &slot), 2);
        // A file browsed for the prayer sound joins the list after it; the Iftar choice keeps its row.
        sounds.push("b.mp3".into());
        assert_eq!(isound_row(&sounds, &slot), 2);
        pick_isound(&sounds, &mut slot, Some(3));
        assert_eq!(slot, "b.mp3");
        pick_isound(&sounds, &mut slot, Some(1));
        assert_eq!((slot.as_str(), isound_row(&sounds, &slot)), (SILENT, 1));
        pick_isound(&sounds, &mut slot, Some(0));
        assert_eq!((slot.as_str(), isound_row(&sounds, &slot)), ("", 0));
    }
}
