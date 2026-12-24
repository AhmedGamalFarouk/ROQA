//! Global shortcuts. Each key is one `RegisterHotKey` on the host thread, so `WM_HOTKEY` arrives in the loop
//! that already runs: no hook, no polling. Windows keeps Win+number and Win+B for its own taskbar (a
//! registration of them fails on this PC), so these use Ctrl+Alt.

use windows::Win32::UI::{
    Input::KeyboardAndMouse::{
        GetKeyboardLayout, HKL, MAPVK_VK_TO_VSC, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
        MapVirtualKeyExW, RegisterHotKey, ToUnicodeEx, UnregisterHotKey, VK_CONTROL, VK_LCONTROL,
        VK_MENU, VK_RMENU,
    },
    WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
};

/// The shortcut groups: the notch, the dock's apps, the dock itself, the hidden-icons flyout, the mic's mute and copying text from the screen.
pub const COUNT: usize = 6;
/// Setting keys, written `hk<key>`.
pub const KEYS: [&str; COUNT] = ["notch", "apps", "dock", "tray", "mic", "ocr"];
/// The keys of each group: apps are 1 to 9, the others one letter.
const LETTERS: [&[u8]; COUNT] = [b"N", b"123456789", b"D", b"B", b"M", b"T"];

/// The id `WM_HOTKEY` carries: the group (from 1) over the key's place in the group.
fn id(group: usize, index: usize) -> i32 {
    (((group + 1) << 4) | index) as i32
}

/// The group and key place a `WM_HOTKEY` id stands for, `None` for an id that is not ours.
pub fn action(id: usize) -> Option<(usize, usize)> {
    let group = (id >> 4).checked_sub(1)?;
    (group < COUNT && (id & 15) < LETTERS[group].len()).then_some((group, id & 15))
}

/// The character Ctrl+Alt with `key` types in `layout`: AltGr layouts (German, Polish, French, ...) read Ctrl+Alt as
/// AltGr, and a registered shortcut would take that character away.
fn typed_with_ctrl_alt(key: u8, layout: HKL) -> Option<char> {
    let mut state = [0u8; 256];
    for held in [VK_CONTROL, VK_LCONTROL, VK_MENU, VK_RMENU] {
        state[usize::from(held.0)] = 0x80;
    }
    let mut typed = [0u16; 4];
    // SAFETY: scalar lookups and a conversion into local buffers; bit 2 of the flags leaves the keyboard state alone.
    let count = unsafe {
        let scan = MapVirtualKeyExW(u32::from(key), MAPVK_VK_TO_VSC, Some(layout));
        ToUnicodeEx(u32::from(key), scan, &state, &mut typed, 4, Some(layout))
    };
    // A control character is what plain Ctrl+letter gives; a dead key (a negative count) counts as typing too.
    char::from_u32(u32::from(typed[0])).filter(|typed| count != 0 && !typed.is_control())
}

/// The layout the user types in now (the foreground window's).
fn foreground_layout() -> HKL {
    // SAFETY: scalar queries of the foreground window's thread and its layout.
    unsafe { GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None)) }
}

fn combo(key: u8) -> String {
    format!("Ctrl+Alt+{}", key as char)
}

/// Why a key does not work as a shortcut.
#[derive(Clone, Copy)]
enum Broken {
    /// Windows refused it: another app owns it.
    Taken,
    /// It types this character on the keyboard in use.
    Types(char),
}

#[derive(Default)]
pub struct Hotkeys {
    /// Groups registered (or tried) now.
    on: [bool; COUNT],
    /// The first key of a group that does not work, and why.
    broken: [Option<(u8, Broken)>; COUNT],
}

impl Hotkeys {
    /// Registers the groups newly wanted and releases the ones no longer wanted.
    pub fn sync(&mut self, want: [bool; COUNT]) {
        for group in 0..COUNT {
            if want[group] == self.on[group] {
                continue;
            }
            (self.on[group], self.broken[group]) = (want[group], None);
            let layout = foreground_layout();
            for (index, &key) in LETTERS[group].iter().enumerate() {
                // shortcut: checked against the layout in use when the group is switched on; a later language
                // change is not re-checked until the switch is toggled.
                if want[group]
                    && let Some(typed) = typed_with_ctrl_alt(key, layout)
                {
                    self.broken[group].get_or_insert((key, Broken::Types(typed)));
                    continue;
                }
                // SAFETY: a thread-bound hotkey (no window) with scalar arguments.
                let done = unsafe {
                    if want[group] {
                        RegisterHotKey(
                            None,
                            id(group, index),
                            MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                            u32::from(key),
                        )
                    } else {
                        UnregisterHotKey(None, id(group, index))
                    }
                };
                if done.is_err() && want[group] {
                    self.broken[group].get_or_insert((key, Broken::Taken));
                }
            }
        }
    }

    /// The keys of a one-key group as people read them ("Ctrl+Alt+D"), while it is on and they work.
    pub fn working(&self, group: usize) -> Option<String> {
        (self.on[group] && self.broken[group].is_none()).then(|| combo(LETTERS[group][0]))
    }
    /// The groups switched on with a key another app holds.
    pub fn conflicts(&self) -> [bool; COUNT] {
        self.broken
            .map(|broken| matches!(broken, Some((_, Broken::Taken))))
    }
    /// What each row says under its name: in plain words why a key does not work, nothing when they all do.
    pub fn notes(&self) -> [String; COUNT] {
        self.broken.map(|broken| match broken {
            Some((key, Broken::Taken)) => format!("{} is taken by another app.", combo(key)),
            Some((key, Broken::Types(typed))) => {
                format!("{} types {typed} on this keyboard.", combo(key))
            }
            None => String::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_has_one_id_that_reads_back() {
        let mut seen = Vec::new();
        for (group, keys) in LETTERS.iter().enumerate() {
            for index in 0..keys.len() {
                let id = id(group, index);
                assert_eq!(action(id as usize), Some((group, index)));
                assert!(!seen.contains(&id));
                seen.push(id);
            }
        }
        assert_eq!(
            (action(0), action(0x10 + 9), action(0x70)),
            (None, None, None)
        );
    }

    #[test]
    fn a_key_that_types_with_altgr_is_left_to_typing() {
        use windows::{
            Win32::UI::Input::KeyboardAndMouse::{
                GetKeyboardLayoutList, KLF_NOTELLSHELL, LoadKeyboardLayoutW, UnloadKeyboardLayout,
            },
            core::w,
        };
        let mut loaded = [HKL::default(); 64];
        // SAFETY: fills a local buffer with the layouts loaded now.
        let count = unsafe { GetKeyboardLayoutList(Some(&mut loaded)) } as usize;
        // SAFETY: loads two system layouts by id; nothing is activated for the user.
        let (us, german) = unsafe {
            (
                LoadKeyboardLayoutW(w!("00000409"), KLF_NOTELLSHELL),
                LoadKeyboardLayoutW(w!("00000407"), KLF_NOTELLSHELL),
            )
        };
        let (Ok(us), Ok(german)) = (us, german) else {
            return;
        };
        let typed = [(b'N', us), (b'7', us), (b'7', german), (b'N', german)]
            .map(|(key, layout)| typed_with_ctrl_alt(key, layout));
        // A loaded layout joins the whole session's language switcher, so German goes before any assert can fail.
        if !loaded[..count].contains(&german) {
            // SAFETY: releases the layout loaded above.
            unsafe { UnloadKeyboardLayout(german) }.expect("German stays in the language switcher");
        }
        // AltGr+7 is { in German.
        assert_eq!(typed, [None, None, Some('{'), None]);
    }

    #[test]
    fn a_row_says_why_a_key_does_not_work() {
        let mut keys = Hotkeys::default();
        assert_eq!(keys.notes()[1], "");
        keys.broken[1] = Some((b'3', Broken::Taken));
        keys.broken[4] = Some((b'M', Broken::Types('µ')));
        assert_eq!(keys.notes()[1], "Ctrl+Alt+3 is taken by another app.");
        assert_eq!(keys.notes()[4], "Ctrl+Alt+M types µ on this keyboard.");
        assert_eq!(keys.conflicts(), [false, true, false, false, false, false]);
    }

    #[test]
    fn a_shortcut_is_only_named_while_it_works() {
        let mut keys = Hotkeys::default();
        assert_eq!(keys.working(2), None, "off");
        keys.on[2] = true;
        assert_eq!(keys.working(2).as_deref(), Some("Ctrl+Alt+D"));
        keys.broken[2] = Some((b'D', Broken::Taken));
        assert_eq!(keys.working(2), None);
    }
}
