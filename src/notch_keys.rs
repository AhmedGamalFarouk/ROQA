//! Keyboard control of the open notch (`cook/design/notch-keys.md`): only after Ctrl+Alt+N gives the notch focus.
//! Pure: what one key does to the focus. The host owns the window, the targets and the drawing.

/// Where the keyboard is: a rail cell (the page shown), or one of the shown page's controls in reading order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Rail(usize),
    Page(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Tab,
    BackTab,
    Enter,
    Esc,
    Home,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Focus goes there; a rail cell other than the shown one shows its page.
    Move(Focus),
    /// The focused control is pressed, as a click on it.
    Press,
    /// The focused slider moves by this fraction.
    Adjust(f32),
    /// The notch closes and focus goes back to the window that had it.
    Close,
    Stay,
}

/// The slider step for Left and Right.
pub const NUDGE: f32 = 0.05;

/// What `key` does at `focus`: `rails` cells, the page shown at `active`, `controls` on it, `slider` when the
/// focused control is one.
pub fn step(
    focus: Focus,
    key: Key,
    active: usize,
    rails: usize,
    controls: usize,
    slider: bool,
) -> Step {
    use Key::*;
    let page = |at: usize| Step::Move(Focus::Page(at));
    let rail = Step::Move(Focus::Rail(active));
    match focus {
        Focus::Rail(at) => match key {
            Left if at > 0 => Step::Move(Focus::Rail(at - 1)),
            Right if at + 1 < rails => Step::Move(Focus::Rail(at + 1)),
            Home if rails > 0 => Step::Move(Focus::Rail(0)),
            End if rails > 0 => Step::Move(Focus::Rail(rails - 1)),
            Tab | Down if controls > 0 => page(0),
            BackTab if controls > 0 => page(controls - 1),
            Esc => Step::Close,
            _ => Step::Stay,
        },
        Focus::Page(at) => match key {
            Left if slider => Step::Adjust(-NUDGE),
            Right if slider => Step::Adjust(NUDGE),
            Right | Down if at + 1 < controls => page(at + 1),
            Left | Up if at > 0 => page(at - 1),
            Tab if at + 1 < controls => page(at + 1),
            BackTab if at > 0 => page(at - 1),
            Tab | BackTab | Esc => rail,
            Enter if !slider => Step::Press,
            _ => Step::Stay,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{Focus::*, Key::*, *};

    #[test]
    fn on_the_rail_arrows_move_pages_and_stop_at_the_ends() {
        assert_eq!(step(Rail(2), Left, 2, 5, 3, false), Step::Move(Rail(1)));
        assert_eq!(step(Rail(2), Right, 2, 5, 3, false), Step::Move(Rail(3)));
        assert_eq!(step(Rail(0), Left, 0, 5, 3, false), Step::Stay);
        assert_eq!(step(Rail(4), Right, 4, 5, 3, false), Step::Stay);
        assert_eq!(step(Rail(2), Home, 2, 5, 3, false), Step::Move(Rail(0)));
        assert_eq!(step(Rail(2), End, 2, 5, 3, false), Step::Move(Rail(4)));
        assert_eq!(step(Rail(2), Up, 2, 5, 3, false), Step::Stay);
        assert_eq!(step(Rail(2), Enter, 2, 5, 3, false), Step::Stay);
    }

    #[test]
    fn tab_and_down_enter_the_page_and_an_empty_page_keeps_the_rail() {
        assert_eq!(step(Rail(1), Tab, 1, 5, 3, false), Step::Move(Page(0)));
        assert_eq!(step(Rail(1), Down, 1, 5, 3, false), Step::Move(Page(0)));
        assert_eq!(step(Rail(1), BackTab, 1, 5, 3, false), Step::Move(Page(2)));
        assert_eq!(step(Rail(1), Tab, 1, 5, 0, false), Step::Stay);
    }

    #[test]
    fn on_a_page_keys_walk_the_controls_and_return_to_the_rail() {
        assert_eq!(step(Page(0), Tab, 3, 5, 3, false), Step::Move(Page(1)));
        assert_eq!(step(Page(1), BackTab, 3, 5, 3, false), Step::Move(Page(0)));
        assert_eq!(step(Page(2), Tab, 3, 5, 3, false), Step::Move(Rail(3)));
        assert_eq!(step(Page(0), BackTab, 3, 5, 3, false), Step::Move(Rail(3)));
        assert_eq!(step(Page(0), Down, 3, 5, 3, false), Step::Move(Page(1)));
        assert_eq!(step(Page(1), Up, 3, 5, 3, false), Step::Move(Page(0)));
        assert_eq!(step(Page(0), Right, 3, 5, 3, false), Step::Move(Page(1)));
        assert_eq!(step(Page(1), Left, 3, 5, 3, false), Step::Move(Page(0)));
        assert_eq!(step(Page(2), Down, 3, 5, 3, false), Step::Stay);
        assert_eq!(step(Page(0), Home, 3, 5, 3, false), Step::Stay);
        assert_eq!(step(Page(0), End, 3, 5, 3, false), Step::Stay);
    }

    #[test]
    fn enter_presses_a_control_and_arrows_move_a_slider() {
        assert_eq!(step(Page(1), Enter, 0, 5, 3, false), Step::Press);
        assert_eq!(step(Page(1), Enter, 0, 5, 3, true), Step::Stay);
        assert_eq!(step(Page(1), Left, 0, 5, 3, true), Step::Adjust(-NUDGE));
        assert_eq!(step(Page(1), Right, 0, 5, 3, true), Step::Adjust(NUDGE));
        assert_eq!(step(Page(1), Tab, 0, 5, 3, true), Step::Move(Page(2)));
    }

    #[test]
    fn esc_goes_back_to_the_rail_then_closes() {
        assert_eq!(step(Page(1), Esc, 4, 5, 3, false), Step::Move(Rail(4)));
        assert_eq!(step(Rail(4), Esc, 4, 5, 3, false), Step::Close);
    }

    #[test]
    fn the_notch_shortcut_is_off_by_default() {
        assert!(!crate::settings::Settings::default().hotkeys[0]);
        assert_eq!(crate::hotkeys::KEYS[0], "notch");
    }
}
