//! The Shortcuts rows: a row's keys are one button left of its switch. Pressed, it waits for the new keys; meanwhile
//! the host registers none of ROQA's shortcuts (`Desktop::sync_shortcuts`), so that they reach this window.

use super::*;
use hotkeys::{Combo, held_with};
use windows::Win32::UI::Input::KeyboardAndMouse::{MOD_SHIFT, VIRTUAL_KEY, VK_ESCAPE, VK_TAB};

/// The keys' buttons, one for each `HOTKEY` row.
pub(super) const KEYS: usize = 0x260;
pub(super) const KEYS_END: usize = KEYS + hotkeys::COUNT - 1;
/// The line under the card's name.
pub(super) const HINT: &str = "Click the keys to change them.";
/// What a row's button and the line under its name say while it waits.
const ASKS: &str = "Press the new keys";
pub(super) const KEEPS: &str = "Esc keeps the old ones.";

#[derive(Default)]
pub(super) struct Shortcuts {
    /// The row that waits for new keys.
    asking: Option<usize>,
    /// The row whose new keys were just refused, and why.
    refused: Option<(usize, String)>,
    /// Why the keys each row has now do not work, from the host.
    notes: [String; hotkeys::COUNT],
}

impl SettingsWindow {
    /// The keys' button of the `HOTKEY` row `id`. Made before the row's switch, which spans the row under it.
    pub(super) fn keys_item(&self, id: usize, page: usize, card: usize) -> Result<Item> {
        let none = HWND::default();
        Ok(Item {
            id: KEYS + (id - HOTKEY),
            kind: Kind::Btn(""),
            page: page as u8,
            card: card as u8,
            h: control(
                self.contents[page],
                w!("Button"),
                "",
                KEYS + (id - HOTKEY),
                WS_CLIPSIBLINGS.0 | BS_NOTIFY as u32,
                WINDOW_EX_STYLE(0),
            )?,
            label: none,
            cap: none,
            row: Cell::new((0, 0)),
        })
    }

    /// Whether a row waits for new keys.
    pub fn asks_keys(&self) -> bool {
        self.shortcuts.asking.is_some()
    }

    /// Why a key of each row does not work, nothing when they all do.
    pub fn set_hotkeys(&mut self, notes: [String; hotkeys::COUNT]) {
        self.shortcuts.notes = notes;
        self.show_keys(&self.current);
        let _ = self.layout();
    }

    /// Writes each row's keys on its button and what there is to say under its name.
    pub(super) fn show_keys(&self, settings: &Settings) {
        let Shortcuts {
            asking,
            refused,
            notes,
        } = &self.shortcuts;
        for (group, combo) in settings.hotkey_keys.iter().enumerate() {
            let (keys, note) = match refused {
                _ if *asking == Some(group) => (ASKS.to_owned(), KEEPS),
                Some((row, why)) if *row == group => (combo.words(group), why.as_str()),
                _ => (combo.words(group), notes[group].as_str()),
            };
            let _ = set_text(self.h(KEYS + group), &keys);
            if let Some(item) = self.items.iter().find(|i| i.id == HOTKEY + group) {
                let _ = set_text(item.cap, note);
            }
        }
    }

    /// A click on a row's keys makes it wait for new ones; losing the keyboard ends the wait.
    pub(super) fn keys_event(&mut self, group: usize, notification: u32) -> Result<()> {
        let asking = &mut self.shortcuts.asking;
        match notification {
            BN_CLICKED => {
                *asking = Some(group);
                self.shortcuts.refused = None;
            }
            BN_KILLFOCUS if *asking == Some(group) => *asking = None,
            _ => return Ok(()),
        }
        self.show_keys(&self.current);
        self.layout()
    }

    /// The page is left: a refusal belongs to the try that got it.
    pub(super) fn forget_refusal(&mut self) {
        if self.shortcuts.refused.take().is_some() {
            self.show_keys(&self.current);
        }
    }

    /// A key while a row waits for new ones; false when none does, or for the Tab that moves on.
    pub(super) fn new_keys(&mut self, message: &MSG) -> Result<bool> {
        let Some(group) = self.shortcuts.asking else {
            return Ok(false);
        };
        let key = VIRTUAL_KEY(message.wParam.0 as u16);
        let pressed = matches!(message.message, WM_KEYDOWN | WM_SYSKEYDOWN);
        let released = matches!(message.message, WM_KEYUP | WM_SYSKEYUP);
        let again = message.lParam.0 & (1 << 30) != 0;
        // The keys to hold are kept from the window: Alt alone would open its menu.
        let Some(held) = held_with(key).filter(|_| released || pressed && !again) else {
            return Ok(true);
        };
        if key == VK_TAB && (held.0 & !MOD_SHIFT.0) == 0 {
            return Ok(false);
        }
        let combo = Combo::pressed(group, held, key.0 as u8);
        // Another app's shortcut takes the press, so only the release comes here.
        let answer = match combo {
            _ if pressed && key == VK_ESCAPE => None,
            Err(why) if pressed => Some(Err(why.to_owned())),
            Err(_) => return Ok(true),
            Ok(combo) => match hotkeys::refused(group, combo, &self.current.hotkey_keys) {
                Some(why) => Some(Err(why)),
                None if pressed => Some(Ok(combo)),
                None => return Ok(true),
            },
        };
        self.shortcuts.asking = None;
        match answer {
            Some(Ok(combo)) => {
                let mut next = self.current.clone();
                (next.hotkeys[group], next.hotkey_keys[group]) = (true, combo);
                self.show(&next);
                if next != self.current {
                    self.current = next.clone();
                    self.change = Some(next);
                    self.say(APPLIED)?;
                }
            }
            Some(Err(why)) => self.shortcuts.refused = Some((group, why)),
            None => {}
        }
        self.show_keys(&self.current);
        self.layout()?;
        Ok(true)
    }

    /// How wide the keys' button of the switch `id` is; 0 for any other row. The DC holds the body font.
    pub(super) fn keys_width(&self, id: usize, scale: f64, dc: HDC) -> i32 {
        let px = |v: i32| (f64::from(v) * scale).round() as i32;
        if !(HOTKEY..HOTKEY + hotkeys::COUNT).contains(&id) {
            return 0;
        }
        let words = text(self.h(KEYS + (id - HOTKEY)), 64);
        if words == ASKS {
            return px(180);
        }
        let caps = caps(dc, &words, 0, 0, scale);
        caps.last().map_or(0, |(first, _)| -first.left) + 2 * px(MARGIN)
    }
}

/// The room round the caps inside their button, for the ring the keyboard's focus draws.
const MARGIN: i32 = 4;

/// Where each key's cap goes, the last first, from `right` leftwards. The DC holds the body font.
fn caps(dc: HDC, words: &str, mut right: i32, middle: i32, scale: f64) -> Vec<(RECT, &str)> {
    let px = |v: i32| (f64::from(v) * scale).round() as i32;
    let keys = words.rsplit('+').filter(|key| !key.is_empty());
    keys.map(|key| {
        let mut letters: Vec<u16> = key.encode_utf16().collect();
        let mut size = RECT::default();
        // SAFETY: measures a local, never empty buffer on the caller's live DC.
        unsafe { DrawTextW(dc, &mut letters, &mut size, DT_CALCRECT | DT_SINGLELINE) };
        let cap = RECT {
            left: right - (size.right + px(12)).max(px(24)),
            top: middle - px(12),
            right,
            bottom: middle + px(12),
        };
        right = cap.left - px(4);
        (cap, key)
    })
    .collect()
}

/// A row's keys as caps, on a lighter ground under the pointer; waiting, a capsule ringed in the accent that asks.
pub(super) fn draw(note: &NMCUSTOMDRAW, p: &Paint) {
    let px = |v: i32| (f64::from(v) * p.scale).round() as i32;
    let (dc, r, h) = (note.hdc, note.rc, note.hdr.hwndFrom);
    let words = text(h, 64);
    let over = note.uItemState.0 & (CDIS_HOT.0 | CDIS_SELECTED.0) != 0;
    let focused = focus_ring(h);
    // High contrast's field colour is the text's own: there a cap is an outline.
    let (face, line) = if p.pal.contrast {
        (swap(p.pal.card), swap(p.pal.text))
    } else {
        (swap(p.pal.field), swap(p.pal.field))
    };
    let flags = DT_CENTER | DT_NOPREFIX;
    // SAFETY: the DC and rectangle come from this custom-draw notification.
    unsafe {
        fill(dc, r, p.pal.card);
        SetBkMode(dc, TRANSPARENT);
        if words == ASKS {
            let (radius, w) = ((r.bottom - r.top) / 2, px(2));
            let inner = RECT {
                left: r.left + w,
                top: r.top + w,
                right: r.right - w,
                bottom: r.bottom - w,
            };
            batch_gdi(dc, r, |b| {
                b.round(r, radius, swap(p.pal.accent), swap(p.pal.accent));
                b.round(inner, radius - w, face, face);
            });
            SelectObject(dc, p.display_meta.into());
            write(dc, &words, r, p.pal.text, flags);
            return;
        }
        SelectObject(dc, p.font.into());
        let middle = (r.top + r.bottom) / 2;
        let caps = caps(dc, &words, r.right - px(MARGIN), middle, p.scale);
        batch_gdi(dc, r, |b| {
            if focused {
                ringed_in(b, r, px(10), p.pal.card, true, p);
            } else if over {
                b.round(r, px(10), swap(p.pal.sel), swap(p.pal.sel));
            }
            for (cap, _) in &caps {
                b.round(*cap, px(6), face, line);
            }
        });
        SelectObject(dc, p.display_meta.into());
        for (cap, key) in &caps {
            write(dc, key, *cap, p.pal.text, flags);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::window_tests::{click, drain, page_of, sample};
    use super::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        MOD_ALT, MOD_CONTROL, SetKeyboardState, VK_CONTROL, VK_F13, VK_F14, VK_MENU, VK_SHIFT,
    };

    /// A key message for the row's button with `held` down, as the host's loop hands it over.
    fn key(window: &mut SettingsWindow, message: u32, held: &[VIRTUAL_KEY], key: VIRTUAL_KEY) {
        let mut state = [0u8; 256];
        for held in held {
            state[usize::from(held.0)] = 0x80;
        }
        // SAFETY: this test thread's own key states, from a buffer of the size Windows reads.
        unsafe { SetKeyboardState(&state) }.unwrap();
        let message = MSG {
            hwnd: window.h(KEYS + 2),
            message,
            wParam: WPARAM(usize::from(key.0)),
            ..Default::default()
        };
        assert!(window.message(&message).unwrap());
        // SAFETY: every key up again.
        unsafe { SetKeyboardState(&[0; 256]) }.unwrap();
    }
    fn face(window: &SettingsWindow) -> String {
        text(window.h(KEYS + 2), 64)
    }
    fn note(window: &SettingsWindow) -> String {
        let row = window.items.iter().find(|i| i.id == HOTKEY + 2).unwrap();
        text(row.cap, 64)
    }
    /// The dock's row waiting for new keys.
    fn asking() -> SettingsWindow {
        let mut window = sample(900, 700);
        window.show_page(page_of(HOTKEY)).unwrap();
        window.set_hotkeys(Default::default());
        assert_eq!(
            (face(&window).as_str(), note(&window).as_str()),
            ("Ctrl+Alt+D", "")
        );
        click(&mut window, KEYS + 2);
        assert!(window.asks_keys());
        assert_eq!(face(&window), ASKS);
        assert_eq!(note(&window), KEEPS);
        window
    }

    #[test]
    fn new_keys_replace_the_old_ones_and_switch_the_shortcut_on() {
        let mut window = asking();
        window.current.hotkeys[2] = false;
        let held = [VK_CONTROL, VK_MENU, VK_SHIFT];
        key(&mut window, WM_KEYDOWN, &held[..1], VK_CONTROL);
        assert!(window.asks_keys(), "a key to hold is not the end");
        key(&mut window, WM_KEYDOWN, &held, VK_F13);
        assert!(!window.asks_keys());
        assert_eq!(face(&window), "Ctrl+Alt+Shift+F13");
        assert_eq!(note(&window), "");
        let change = window.take_change().unwrap();
        assert!(change.hotkeys[2] && checked(window.h(HOTKEY + 2)));
        assert_eq!(change.hotkey_keys[2].to_string(), "Ctrl+Alt+Shift+F13");
    }

    #[test]
    fn too_few_keys_or_taken_ones_leave_the_old_and_say_why() {
        let mut window = asking();
        let (ctrl, c) = ([VK_CONTROL], VIRTUAL_KEY(u16::from(b'C')));
        key(&mut window, WM_KEYDOWN, &ctrl, c);
        assert!(!window.asks_keys());
        assert_eq!(face(&window), "Ctrl+Alt+D");
        assert_eq!(note(&window), "Hold two of Ctrl, Alt, Shift, Win.");
        // The host's own words come after it and do not hide it, a new try does.
        window.set_hotkeys(Default::default());
        assert_eq!(note(&window), "Hold two of Ctrl, Alt, Shift, Win.");
        click(&mut window, KEYS + 2);
        assert_eq!(note(&window), KEEPS);
        let n = VIRTUAL_KEY(u16::from(b'N'));
        key(&mut window, WM_KEYDOWN, &[VK_CONTROL, VK_MENU], n);
        assert_eq!(note(&window), "ROQA already uses Ctrl+Alt+N.");
        assert!(window.take_change().is_none());
        // Leaving the page forgets it.
        window.show_page(0).unwrap();
        assert_eq!(note(&window), "");
    }

    /// Windows hands another app's shortcut to that app: this window sees the key come up, never go down.
    #[test]
    fn keys_another_app_takes_are_told_by_their_release() {
        let mut window = asking();
        let held = [VK_CONTROL, VK_MENU, VK_SHIFT];
        key(&mut window, WM_KEYUP, &held, VK_F14);
        assert!(window.asks_keys(), "nobody has them: a stray release");
        let mut other = hotkeys::Hotkeys::default();
        let mut want = [None; hotkeys::COUNT];
        want[0] = Combo::pressed(0, MOD_CONTROL | MOD_ALT | MOD_SHIFT, VK_F14.0 as u8).ok();
        other.sync(want);
        key(&mut window, WM_KEYUP, &held, VK_F14);
        other.sync([None; hotkeys::COUNT]);
        assert!(!window.asks_keys());
        assert_eq!(note(&window), "Another app uses Ctrl+Alt+Shift+F14.");
    }

    #[test]
    fn esc_and_the_lost_focus_keep_the_old_keys() {
        let mut window = asking();
        key(&mut window, WM_KEYDOWN, &[], VK_ESCAPE);
        assert!(!window.asks_keys() && !window.closed());
        assert_eq!(face(&window), "Ctrl+Alt+D");
        assert_eq!(note(&window), "");
        click(&mut window, KEYS + 2);
        // SAFETY: the notification Windows sends when the hidden test window's button loses the keyboard.
        unsafe {
            SendMessageW(
                window.window,
                WM_COMMAND,
                Some(WPARAM((KEYS + 2) | (BN_KILLFOCUS as usize) << 16)),
                None,
            );
        }
        for message in drain(window.window) {
            window.message(&message).unwrap();
        }
        assert!(!window.asks_keys());
        assert_eq!(face(&window), "Ctrl+Alt+D");
        assert!(window.take_change().is_none());
    }

    #[test]
    fn the_keys_stand_left_of_their_switch_and_come_before_it_with_tab() {
        let window = asking();
        for group in 0..hotkeys::COUNT {
            let at = |id| window.items.iter().position(|i| i.id == id).unwrap();
            assert_eq!(at(KEYS + group) + 1, at(HOTKEY + group));
            let place = |id| {
                let mut r = RECT::default();
                // SAFETY: a rectangle query of a live hidden control.
                unsafe { GetWindowRect(window.h(id), &mut r) }.unwrap();
                r
            };
            let (keys, row) = (place(KEYS + group), place(HOTKEY + group));
            assert!(keys.right < row.right - 40 && keys.left > row.left + 200);
            assert_eq!(keys.bottom - keys.top, 32);
            assert_eq!(keys.right - keys.left == 180, group == 2, "only one asks");
        }
    }
}
