//! Global shortcuts. Each key is one `RegisterHotKey` on the host thread, so `WM_HOTKEY` arrives in the loop
//! that already runs: no hook, no polling. Windows keeps Win+number and Win+B for its own taskbar (a
//! registration of them fails on this PC), so these start as Ctrl+Alt; Settings changes them.

use windows::Win32::UI::{
    Input::KeyboardAndMouse::{
        GetKeyState, GetKeyboardLayout, HKL, HOT_KEY_MODIFIERS, MAPVK_VK_TO_VSC, MOD_ALT,
        MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, MapVirtualKeyExW, RegisterHotKey,
        ToUnicodeEx, UnregisterHotKey, VIRTUAL_KEY, VK_CONTROL, VK_F1, VK_F24, VK_LCONTROL,
        VK_LWIN, VK_MENU, VK_RMENU, VK_RWIN, VK_SHIFT,
    },
    WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
};

/// The shortcut groups: the notch, the dock's apps, the dock itself, the hidden-icons flyout, the mic's mute and copying text from the screen.
pub const COUNT: usize = 6;
/// Setting keys, written `hk<key>`.
pub const KEYS: [&str; COUNT] = ["notch", "apps", "dock", "tray", "mic", "ocr"];
/// The dock's apps: the one group with nine keys, 1 to 9.
pub const APPS: usize = 1;
/// The keys to hold, in the order people say them.
const HELD: [(HOT_KEY_MODIFIERS, VIRTUAL_KEY, &str); 4] = [
    (MOD_CONTROL, VK_CONTROL, "Ctrl"),
    (MOD_ALT, VK_MENU, "Alt"),
    (MOD_SHIFT, VK_SHIFT, "Shift"),
    (MOD_WIN, VK_LWIN, "Win"),
];

/// A shortcut's keys: the ones held and the one pressed with them (the first of 1 to 9 for the dock's apps).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Combo {
    held: HOT_KEY_MODIFIERS,
    key: u8,
}

/// Each group's keys until they are changed.
pub const DEFAULTS: [Combo; COUNT] = {
    const fn with(key: u8) -> Combo {
        let held = HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0);
        Combo { held, key }
    }
    [
        with(b'N'),
        with(b'1'),
        with(b'D'),
        with(b'B'),
        with(b'M'),
        with(b'T'),
    ]
};

impl Combo {
    /// The keys `group` gets when `key` is pressed with `held`, or what its row says instead. One held key is not
    /// enough: Ctrl+C would copy nothing anywhere.
    pub fn pressed(group: usize, held: HOT_KEY_MODIFIERS, key: u8) -> Result<Self, &'static str> {
        if held.0.count_ones() < 2 {
            return Err("Hold two of Ctrl, Alt, Shift, Win.");
        }
        let function = VK_F1.0 as u8..=VK_F24.0 as u8;
        match key {
            b'1'..=b'9' if group == APPS => Ok(Self { held, key: b'1' }),
            _ if group == APPS => Err("Press a number from 1 to 9."),
            b'0'..=b'9' | b'A'..=b'Z' => Ok(Self { held, key }),
            _ if function.contains(&key) => Ok(Self { held, key }),
            _ => Err("Use a letter, number or F key."),
        }
    }

    /// `group`'s keys as they are saved ("Ctrl+Alt+D").
    pub fn parse(group: usize, text: &str) -> Option<Self> {
        let (names, key) = text.rsplit_once('+')?;
        let mut held = HOT_KEY_MODIFIERS(0);
        for name in names.split('+') {
            held |= HELD.iter().find(|known| known.2 == name)?.0;
        }
        let key = match (key.as_bytes(), key.strip_prefix('F')) {
            (&[key], _) => key,
            (_, Some(number)) => {
                let number: u8 = number.parse().ok().filter(|n| (1..=24).contains(n))?;
                VK_F1.0 as u8 + (number - 1)
            }
            _ => return None,
        };
        Self::pressed(group, held, key).ok()
    }

    /// Its keys as `group`'s row draws them, a cap for each part between the pluses ("Ctrl+Alt+1 to 9").
    pub fn words(self, group: usize) -> String {
        if group == APPS {
            format!("{self} to 9")
        } else {
            self.to_string()
        }
    }

    /// The keys held, for the caller that must let go of them.
    pub fn held_keys(self) -> Vec<VIRTUAL_KEY> {
        let held = HELD.iter().filter(|(held, ..)| self.held.contains(*held));
        held.map(|(_, key, _)| *key).collect()
    }

    fn with(self, key: u8) -> String {
        Self { key, ..self }.to_string()
    }

    /// The keys it stands for in `group`.
    fn keys(self, group: usize) -> std::ops::RangeInclusive<u8> {
        self.key..=if group == APPS { b'9' } else { self.key }
    }
}

/// As it is saved and said: "Ctrl+Alt+D".
impl std::fmt::Display for Combo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (held, _, name) in HELD {
            if self.held.contains(held) {
                write!(f, "{name}+")?;
            }
        }
        f.write_str(&name(self.key))
    }
}

fn name(key: u8) -> String {
    match key.checked_sub(VK_F1.0 as u8) {
        Some(function) => format!("F{}", function + 1),
        None => (key as char).to_string(),
    }
}

/// The keys to hold that are down now, or none when `key` is itself one of them.
pub fn held_with(key: VIRTUAL_KEY) -> Option<HOT_KEY_MODIFIERS> {
    if key == VK_RWIN || HELD.iter().any(|(_, held, _)| *held == key) {
        return None;
    }
    // SAFETY: a scalar query of this thread's keys as of its last message.
    let down = |key: VIRTUAL_KEY| unsafe { GetKeyState(i32::from(key.0)) } < 0;
    let held = HELD.iter().filter(|(_, held, _)| down(*held));
    let right = if down(VK_RWIN) { MOD_WIN.0 } else { 0 };
    Some(HOT_KEY_MODIFIERS(
        held.fold(right, |all, held| all | held.0.0),
    ))
}

/// Why `group` cannot have `combo`, as its row says it; `all` are every group's keys now. Asked while none of ROQA's
/// shortcuts is registered: its own would look taken.
pub fn refused(group: usize, combo: Combo, all: &[Combo; COUNT]) -> Option<String> {
    let mut others = all.iter().enumerate().filter(|(other, _)| *other != group);
    if others.any(|(other, theirs)| {
        theirs.held == combo.held
            && combo
                .keys(group)
                .any(|key| theirs.keys(other).contains(&key))
    }) {
        return Some(format!("ROQA already uses {combo}."));
    }
    let layout = foreground_layout();
    combo.keys(group).find_map(|key| {
        let broken = register(combo.held, key, SPARE, layout).err();
        // SAFETY: releases the registration above; an id that is not registered is an ignored error.
        let _ = unsafe { UnregisterHotKey(None, SPARE) };
        broken.map(|broken| broken.words(combo, key))
    })
}

/// The id `WM_HOTKEY` carries: the group (from 1) over the key's place in the group.
const fn id(group: usize, index: usize) -> i32 {
    (((group + 1) << 4) | index) as i32
}
/// The id that tries a key: no group's.
const SPARE: i32 = id(COUNT, 0);

/// The group and key place a `WM_HOTKEY` id stands for, `None` for an id that is not ours.
pub fn action(id: usize) -> Option<(usize, usize)> {
    let group = (id >> 4).checked_sub(1)?;
    let keys = if group == APPS { 9 } else { 1 };
    (group < COUNT && (id & 15) < keys).then_some((group, id & 15))
}

/// The character `held` with `key` types in `layout`: AltGr layouts (German, Polish, French, ...) read Ctrl+Alt as
/// AltGr, and a registered shortcut would take that character away.
fn typed(held: HOT_KEY_MODIFIERS, key: u8, layout: HKL) -> Option<char> {
    if !held.contains(MOD_CONTROL | MOD_ALT) || held.contains(MOD_WIN) {
        return None;
    }
    let mut state = [0u8; 256];
    for held in [VK_CONTROL, VK_LCONTROL, VK_MENU, VK_RMENU] {
        state[usize::from(held.0)] = 0x80;
    }
    if held.contains(MOD_SHIFT) {
        state[usize::from(VK_SHIFT.0)] = 0x80;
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

/// Registers one key under `id`, unless it types something.
fn register(held: HOT_KEY_MODIFIERS, key: u8, id: i32, layout: HKL) -> Result<(), Broken> {
    if let Some(typed) = typed(held, key, layout) {
        return Err(Broken::Types(typed));
    }
    // SAFETY: a thread-bound hotkey (no window) with scalar arguments.
    unsafe { RegisterHotKey(None, id, held | MOD_NOREPEAT, u32::from(key)) }
        .map_err(|_| Broken::Taken)
}

/// Why a key does not work as a shortcut.
#[derive(Clone, Copy)]
enum Broken {
    /// Windows refused it: another app owns it.
    Taken,
    /// It types this character on the keyboard in use.
    Types(char),
}
impl Broken {
    fn words(self, combo: Combo, key: u8) -> String {
        let keys = combo.with(key);
        match self {
            Self::Taken => format!("Another app uses {keys}."),
            Self::Types(typed) => format!("{keys} types {typed} on this keyboard."),
        }
    }
}

#[derive(Default)]
pub struct Hotkeys {
    /// The keys registered (or tried) now; none for a group that is off.
    on: [Option<Combo>; COUNT],
    /// The first key of a group that does not work, and why.
    broken: [Option<(u8, Broken)>; COUNT],
}

impl Hotkeys {
    /// Registers the groups newly wanted or with other keys, and releases what is no longer wanted; false when
    /// nothing changed.
    pub fn sync(&mut self, want: [Option<Combo>; COUNT]) -> bool {
        if self.on == want {
            return false;
        }
        let changed = |on: &[Option<Combo>; COUNT], group: &usize| on[*group] != want[*group];
        // First every release: a group may want keys another one lets go of.
        for group in (0..COUNT).filter(|group| changed(&self.on, group)) {
            for index in 0..self.on[group].map_or(0, |old| old.keys(group).len()) {
                // SAFETY: a thread-bound hotkey (no window); one that never registered is an ignored error.
                let _ = unsafe { UnregisterHotKey(None, id(group, index)) };
            }
            self.broken[group] = None;
        }
        for group in (0..COUNT).filter(|group| changed(&self.on, group)) {
            let Some(combo) = want[group] else { continue };
            let layout = foreground_layout();
            for (index, key) in combo.keys(group).enumerate() {
                // shortcut: checked against the layout in use when the group is switched on; a later language
                // change is not re-checked until the switch is toggled.
                if let Err(broken) = register(combo.held, key, id(group, index), layout) {
                    self.broken[group].get_or_insert((key, broken));
                }
            }
        }
        self.on = want;
        true
    }

    /// The keys of a one-key group as people read them ("Ctrl+Alt+D"), while it is on and they work.
    pub fn working(&self, group: usize) -> Option<String> {
        self.on[group]
            .filter(|_| self.broken[group].is_none())
            .map(|combo| combo.to_string())
    }
    /// The groups switched on with a key another app holds.
    pub fn conflicts(&self) -> [bool; COUNT] {
        self.broken
            .map(|broken| matches!(broken, Some((_, Broken::Taken))))
    }
    /// What each row says under its name: in plain words why a key does not work, nothing when they all do.
    pub fn notes(&self) -> [String; COUNT] {
        std::array::from_fn(|group| {
            self.on[group]
                .zip(self.broken[group])
                .map(|(combo, (key, broken))| broken.words(combo, key))
                .unwrap_or_default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_has_one_id_that_reads_back() {
        let mut seen = Vec::new();
        for (group, combo) in DEFAULTS.iter().enumerate() {
            for index in 0..combo.keys(group).len() {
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
        let ctrl_alt = MOD_CONTROL | MOD_ALT;
        let typed = [
            (ctrl_alt, b'N', us),
            (ctrl_alt, b'7', us),
            (ctrl_alt, b'7', german),
            (ctrl_alt, b'N', german),
            (ctrl_alt | MOD_WIN, b'7', german), // Windows key: nothing is typed
            (MOD_CONTROL | MOD_SHIFT, b'7', german),
        ]
        .map(|(held, key, layout)| typed(held, key, layout));
        // A loaded layout joins the whole session's language switcher, so German goes before any assert can fail.
        if !loaded[..count].contains(&german) {
            // SAFETY: releases the layout loaded above.
            unsafe { UnloadKeyboardLayout(german) }.expect("German stays in the language switcher");
        }
        // AltGr+7 is { in German.
        assert_eq!(typed, [None, None, Some('{'), None, None, None]);
    }

    #[test]
    fn a_row_says_why_a_key_does_not_work() {
        let mut keys = Hotkeys::default();
        assert_eq!(keys.notes()[1], "");
        keys.on = DEFAULTS.map(Some);
        keys.broken[1] = Some((b'3', Broken::Taken));
        keys.broken[4] = Some((b'M', Broken::Types('µ')));
        assert_eq!(keys.notes()[1], "Another app uses Ctrl+Alt+3.");
        assert_eq!(keys.notes()[4], "Ctrl+Alt+M types µ on this keyboard.");
        assert_eq!(keys.conflicts(), [false, true, false, false, false, false]);
    }

    #[test]
    fn a_shortcut_is_only_named_while_it_works() {
        let mut keys = Hotkeys::default();
        assert_eq!(keys.working(2), None, "off");
        keys.on[2] = Some(DEFAULTS[2]);
        assert_eq!(keys.working(2).as_deref(), Some("Ctrl+Alt+D"));
        keys.broken[2] = Some((b'D', Broken::Taken));
        assert_eq!(keys.working(2), None);
    }

    #[test]
    fn two_held_keys_and_a_plain_one_make_a_shortcut() {
        let (dock, ctrl_shift) = (2, MOD_CONTROL | MOD_SHIFT);
        let made = |group, held, key| Combo::pressed(group, held, key).map(|c| c.to_string());
        let few = Err("Hold two of Ctrl, Alt, Shift, Win.");
        for (held, key, then) in [
            (ctrl_shift, b'J', Ok("Ctrl+Shift+J".to_owned())),
            (MOD_WIN | MOD_ALT, b'0', Ok("Alt+Win+0".to_owned())),
            (
                ctrl_shift,
                VK_F1.0 as u8 + 4,
                Ok("Ctrl+Shift+F5".to_owned()),
            ),
            (MOD_CONTROL, b'C', few.clone()),
            (HOT_KEY_MODIFIERS(0), b'C', few),
            (ctrl_shift, b' ', Err("Use a letter, number or F key.")),
        ] {
            assert_eq!(made(dock, held, key), then);
        }
        // The dock's apps keep their numbers: any of the nine picks what is held.
        assert_eq!(made(APPS, ctrl_shift, b'7'), Ok("Ctrl+Shift+1".to_owned()));
        assert_eq!(
            made(APPS, ctrl_shift, b'J'),
            Err("Press a number from 1 to 9.")
        );
        assert_eq!(DEFAULTS[dock].words(dock), "Ctrl+Alt+D");
        assert_eq!(DEFAULTS[APPS].words(APPS), "Ctrl+Alt+1 to 9");
    }

    #[test]
    fn saved_keys_read_back_and_junk_is_refused() {
        for text in ["Ctrl+Alt+D", "Ctrl+Alt+Shift+Win+7", "Shift+Win+F24"] {
            let read = Combo::parse(0, text).map(|combo| combo.to_string());
            assert_eq!(read.as_deref(), Some(text));
        }
        for bad in [
            "",
            "D",
            "Ctrl+D",
            "Ctrl+Ctrl+D",
            "Ctrl+Alt+",
            "Ctrl+Alt+d",
            "Ctrl+Alt+F25",
            "Ctrl+Alt+F0",
            "Ctrl+Fn+D",
            "Ctrl+Alt+é",
        ] {
            assert_eq!(Combo::parse(0, bad), None, "{bad:?}");
        }
        assert_eq!(Combo::parse(APPS, "Ctrl+Alt+D"), None);
    }

    #[test]
    fn keys_in_use_are_refused_and_the_words_say_by_whom() {
        // Far from what any app uses, ROQA itself among them.
        let rare = MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_WIN;
        let key = |group, key: u8| Combo::pressed(group, rare, key).unwrap();
        let (free, five) = (key(0, VK_F24.0 as u8), key(0, b'5'));
        let mut all = DEFAULTS;
        (all[0], all[APPS]) = (key(0, VK_F24.0 as u8 - 3), key(APPS, b'1'));
        assert_eq!(refused(0, all[0], &all), None, "its own keys");
        assert_eq!(refused(0, free, &all), None);
        let ours = Some("ROQA already uses Ctrl+Alt+Shift+Win+5.".to_owned());
        assert_eq!(refused(0, five, &all), ours, "one of the dock's nine");
        assert_eq!(refused(APPS, five, &all), None, "which are its own");
        // Someone else holds them.
        let mut other = Hotkeys::default();
        let mut want = [None; COUNT];
        want[0] = Some(free);
        other.sync(want);
        assert!(other.notes()[0].is_empty());
        let taken = format!("Another app uses {free}.");
        assert_eq!(refused(2, free, &all), Some(taken));
        other.sync([None; COUNT]);
        assert_eq!(refused(2, free, &all), None, "let go");
    }

    #[test]
    fn two_shortcuts_can_swap_their_keys() {
        let rare = MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_WIN;
        let key = |n: u16| Some(Combo::pressed(0, rare, (VK_F24.0 - n) as u8).unwrap());
        let mut keys = Hotkeys::default();
        keys.sync([key(1), None, key(2), None, None, None]);
        assert!(keys.sync([key(2), None, key(1), None, None, None]));
        assert_eq!(keys.notes(), [const { String::new() }; COUNT]);
        assert!(!keys.sync(keys.on), "nothing new");
        keys.sync([None; COUNT]);
    }
}
