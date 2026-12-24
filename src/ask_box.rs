//! The small box ROQA asks one thing in: a reminder ("in 20 min stretch", "call mum at 5pm"), how long a timer runs
//! ("1h 30") or a city. A modeless dialog like the window picker, because the notch never takes keyboard focus. Under
//! the field it says what the words typed so far mean, or lists the cities they may be. Enter or its button takes them.
//! It wears the Settings look: a filled capsule field and capsule buttons, Cancel then its own at the right.

use crate::{
    cities::{self, PcClock, Place},
    cities_os,
    dialog::{ACTION, CLOSE, RELAYOUT, control, corner, dialog_proc, empty_dialog, home, wide},
    layout::Bounds,
    picker_font::PickerFont,
    prayer_os, remind,
    settings::Settings,
    settings_window::Look,
    timer::wall_now,
    weather::MAX_CITY,
};
use std::cell::RefCell;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, RECT, WPARAM},
        Graphics::Gdi::{HDC, InvalidateRect},
        UI::{
            Controls::{
                CDDS_PREPAINT, CDRF_SKIPDEFAULT, DRAWITEMSTRUCT, EM_SETLIMITTEXT, NM_CUSTOMDRAW,
                NMCUSTOMDRAW, NMHDR,
            },
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{
                GetFocus, SetFocus, VIRTUAL_KEY, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_UP,
            },
            WindowsAndMessaging::*,
        },
    },
    core::{PCWSTR, Result, w},
};

const LINE: usize = 100;
const STATUS: usize = 102;
const LIST: usize = 103;
const SET: usize = 1;
/// A listed city's row, in DIPs, and the most of them.
const ROW: f64 = 36.0;
const ROWS: usize = 4;

/// What the box asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// A reminder. A Unix day number is the day it is for (the Calendar's Remind me), and not a count from today, so a
    /// box left open past midnight still lands on the day it was opened for.
    Remind(Option<i64>),
    /// How long a timer runs.
    Timer,
    City,
}
impl Ask {
    /// The window's title, the question, the line under it until the words say something, what that line says to words
    /// the button cannot take, and the button.
    fn words(self) -> [&'static str; 5] {
        match self {
            Self::Remind(None) => [
                "ROQA reminder",
                "Say when, then what",
                "In 20 min stretch. At 17:30 call mum.",
                "Try: in 20 min stretch",
                "Set",
            ],
            Self::Remind(Some(_)) => [
                "ROQA reminder",
                "What time, then what",
                "At 9:00 call mum.",
                "Try: at 9:00 call mum",
                "Set",
            ],
            Self::Timer => [
                "ROQA timer",
                "How long?",
                "40 min, 1h 30 or 90 sec.",
                "Try: 40 min",
                "Start",
            ],
            Self::City => [
                "ROQA city",
                "Your city",
                "Type a few letters.",
                "Type a few letters.",
                "Choose",
            ],
        }
    }
}

/// What the box was told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Seconds from now, and the label.
    Remind(u64, String),
    /// Seconds.
    Timer(u64),
    City(Place),
    /// A city ROQA's own list does not have, as typed: it is looked up on the web.
    Online(String),
}

/// What the open box's dialog procedure draws: the look, the field's capsule (client pixels) and the cities listed.
struct Face {
    look: Look,
    field: RECT,
    found: Vec<Place>,
}
thread_local! {
    static FACE: RefCell<Option<Face>> = const { RefCell::new(None) };
}

/// The cities listed under the field.
fn found<T>(read: impl FnOnce(&[Place]) -> T) -> T {
    FACE.with(|cell| {
        read(
            cell.borrow()
                .as_ref()
                .map_or(&[][..], |face| &face.found[..]),
        )
    })
}

/// Where each part goes in a `width` x `height` client, in pixels from `px` (DIPs): label, field capsule, status,
/// Cancel, Set. 16 round the edge, 8 between the field and the hint, the buttons right-aligned 8 apart.
fn places(width: i32, height: i32, px: impl Fn(f64) -> i32) -> [RECT; 5] {
    let rect = |left, top, w, h| RECT {
        left,
        top,
        right: left + w,
        bottom: top + h,
    };
    let (margin, line, button) = (px(16.0), px(32.0), px(100.0));
    let inner = (width - margin * 2).max(1);
    let field = margin + px(28.0);
    let buttons = height - margin - line;
    let set = width - margin - button;
    [
        rect(margin, margin, inner, px(20.0)),
        rect(margin, field, inner, line),
        rect(margin, field + line + px(8.0), inner, px(20.0)),
        rect(set - px(8.0) - button, buttons, button, line),
        rect(set, buttons, button, line),
    ]
}

/// The box's dialog procedure: the Settings surface, field, inks, rows and buttons; everything else is the shared one.
unsafe extern "system" fn ask_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    let handled = FACE.with(|cell| {
        let guard = cell.try_borrow().ok()?;
        let Face { look, field, found } = guard.as_ref()?;
        match message {
            WM_ERASEBKGND => {
                let mut client = RECT::default();
                // SAFETY: our own live dialog; the DC is the one this message carries.
                unsafe { GetClientRect(hwnd, &mut client) }.ok()?;
                // SAFETY: scalar queries of our own field's edit.
                let focused = unsafe {
                    let edit = GetDlgItem(Some(hwnd), LINE as i32).ok()?;
                    GetFocus() == edit
                        && SendMessageW(edit, WM_QUERYUISTATE, None, None).0 as u32 & UISF_HIDEFOCUS
                            == 0
                };
                look.back(HDC(wparam.0 as *mut _), client, *field, focused);
                Some(1)
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
                // SAFETY: scalar query of the child this message names.
                let id = unsafe { GetDlgCtrlID(HWND(lparam.0 as *mut _)) } as usize;
                let edit = message == WM_CTLCOLOREDIT;
                Some(look.ink(HDC(wparam.0 as *mut _), edit, id == STATUS))
            }
            WM_DRAWITEM => {
                // SAFETY: for WM_DRAWITEM lparam is a DRAWITEMSTRUCT that lives through this call.
                let item = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
                let place = found.get(item.itemID as usize)?;
                look.city(item, &place.name, &place.area);
                Some(1)
            }
            WM_NOTIFY => {
                // SAFETY: for WM_NOTIFY lparam is an NMHDR that lives through this call; only a custom-draw
                // notification (checked first) is an NMCUSTOMDRAW, and only buttons send one here.
                if unsafe { (*(lparam.0 as *const NMHDR)).code } != NM_CUSTOMDRAW {
                    return None;
                }
                // SAFETY: the code says this is an NMCUSTOMDRAW.
                let note = unsafe { &*(lparam.0 as *const NMCUSTOMDRAW) };
                if note.dwDrawStage != CDDS_PREPAINT {
                    return None;
                }
                look.push(note, note.hdr.idFrom == SET);
                // SAFETY: the result of this notification (DWLP_MSGRESULT, offset 0), on our own dialog.
                unsafe {
                    SetWindowLongPtrW(hwnd, WINDOW_LONG_PTR_INDEX(0), CDRF_SKIPDEFAULT as isize)
                };
                Some(1)
            }
            _ => None,
        }
    });
    match handled {
        Some(result) => result,
        // SAFETY: forwards the same arguments to the shared dialog procedure.
        None => unsafe { dialog_proc(hwnd, message, wparam, lparam) },
    }
}

/// Letters enough to look for a city by, once ROQA's own list has none that fits.
fn unlisted(line: &str) -> bool {
    line.chars().count() > 1
}

fn set_text(window: HWND, words: &str) {
    let words = wide(words);
    // SAFETY: our own live window or control; the terminated text is copied by the call.
    let _ = unsafe { SetWindowTextW(window, PCWSTR(words.as_ptr())) };
}

pub struct AskBox {
    ask: Ask,
    window: HWND,
    label: HWND,
    line: HWND,
    status: HWND,
    list: HWND,
    close: HWND,
    set: HWND,
    font: Option<PickerFont>,
    /// The work area of the monitor it centres on.
    work: Bounds,
    placed: bool,
    closed: bool,
    /// ROQA's city list, unpacked for as long as the box asks for a city; empty otherwise.
    cities: String,
    pc: PcClock,
    /// The letters the listed cities were found for.
    typed: String,
    /// What it was told, which the host takes once.
    answer: Option<Answer>,
}

impl AskBox {
    pub fn create(work: Bounds, ask: Ask, settings: &Settings) -> Result<Self> {
        let made = Self::build(work, ask, settings)?;
        // SAFETY: an explicit user click; Windows keeps its normal foreground rules, so focus is only
        // moved when the foreground was granted.
        unsafe {
            let _ = ShowWindow(made.window, SW_SHOWNOACTIVATE);
            if SetForegroundWindow(made.window).as_bool() {
                let _ = SetFocus(Some(made.line)); // also an error when nothing had the focus
            }
        }
        Ok(made)
    }

    /// The box, not shown yet.
    fn build(work: Bounds, ask: Ask, settings: &Settings) -> Result<Self> {
        let [title, question, hint, _, set] = ask.words();
        FACE.with(|cell| {
            cell.replace(Some(Face {
                // The look's font and scale are set by the first layout.
                look: Look::new(settings, Default::default(), 1.0),
                field: RECT::default(),
                found: Vec::new(),
            }))
        });
        let window = empty_dialog(300, 120, Some(ask_proc), WINDOW_EX_STYLE(0))?;
        let part =
            |class, title, id, style| control(window, class, title, id, style, WINDOW_EX_STYLE(0));
        let stop = WS_TABSTOP.0;
        let rows = LBS_NOTIFY | LBS_OWNERDRAWFIXED | LBS_NODATA | LBS_NOINTEGRALHEIGHT;
        let mut made = Self {
            ask,
            window,
            label: part(w!("Static"), question, 99, 0)?,
            line: part(w!("Edit"), "", LINE, ES_AUTOHSCROLL as u32 | stop)?,
            status: part(w!("Static"), hint, STATUS, 0)?,
            list: part(w!("ListBox"), "", LIST, rows as u32 | stop)?,
            close: part(w!("Button"), "Cancel", CLOSE, stop)?,
            set: part(w!("Button"), set, SET, BS_DEFPUSHBUTTON as u32 | stop)?,
            font: None,
            work,
            placed: false,
            closed: false,
            cities: if ask == Ask::City {
                cities_os::list().unwrap_or_default()
            } else {
                String::new()
            },
            pc: cities_os::pc_clock(),
            typed: String::new(),
            answer: None,
        };
        made.relayout(false)?;
        let limit = if ask == Ask::City { MAX_CITY } else { 128 };
        // SAFETY: the owned dialog and its children are live; the text is copied by the call.
        unsafe {
            let _ = ShowWindow(made.list, SW_HIDE);
            SendMessageW(made.line, EM_SETLIMITTEXT, Some(WPARAM(limit)), None);
        }
        set_text(window, title);
        Ok(made)
    }

    /// Handles this box's messages; true when `message` was its own.
    pub fn message(&mut self, message: &MSG) -> Result<bool> {
        // SAFETY: scalar query of our own live dialog.
        let ours =
            message.hwnd == self.window || unsafe { IsChild(self.window, message.hwnd) }.as_bool();
        if ours && (WM_KEYFIRST..=WM_KEYLAST).contains(&message.message) {
            let key = (message.message == WM_KEYDOWN).then_some(message.wParam.0 as u16);
            match key.map(VIRTUAL_KEY) {
                Some(VK_ESCAPE) => self.closed = true,
                Some(VK_RETURN) if message.hwnd == self.line => self.submit(),
                Some(key @ (VK_UP | VK_DOWN)) if message.hwnd == self.line => {
                    let rows = found(<[Place]>::len);
                    let at = self.row();
                    self.select(if key == VK_UP {
                        at.saturating_sub(1)
                    } else {
                        (at + 1).min(rows.saturating_sub(1))
                    });
                }
                // Tab moves the focus, Enter and Space press the focused button, and the rest is typed.
                // SAFETY: a live dialog and message on their own thread.
                _ => return Ok(unsafe { IsDialogMessageW(self.window, message) }.as_bool()),
            }
            return Ok(true);
        }
        if message.hwnd != self.window {
            return Ok(false);
        }
        match message.message {
            ACTION => match message.wParam.0 & 0xffff {
                SET => self.submit(),
                CLOSE => self.closed = true,
                LIST if (message.wParam.0 >> 16) as u32 == LBN_DBLCLK => self.submit(),
                // New words, or the focus: say what they mean, and repaint the capsule, which wears the focus ring.
                LINE => {
                    self.preview()?;
                    // SAFETY: a repaint of our own live dialog.
                    let _ = unsafe { InvalidateRect(Some(self.window), None, true) };
                }
                _ => {}
            },
            RELAYOUT => self.relayout(false)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The words in the field.
    fn line(&self) -> String {
        let mut text = [0u16; 129];
        // SAFETY: our own edit control; Windows writes at most the slice's length.
        let length = unsafe { GetWindowTextW(self.line, &mut text) }.max(0) as usize;
        String::from_utf16_lossy(&text[..length]).trim().to_owned()
    }

    /// What the words typed ask for, or the city chosen under them.
    fn told(&self) -> Option<Answer> {
        let line = self.line();
        match self.ask {
            Ask::Remind(day) => {
                let now = prayer_os::local_now().offset_min;
                let offset = |utc| prayer_os::offset_at(utc, now);
                let (ahead, label) = remind::wait(&line, day, wall_now(), offset)?;
                Some(Answer::Remind(ahead, label))
            }
            Ask::Timer => remind::length(&line).map(Answer::Timer),
            Ask::City => found(|found| found.get(self.row()).cloned())
                .map(Answer::City)
                .or_else(|| unlisted(&line).then_some(Answer::Online(line))),
        }
    }

    /// Under the field: when the words typed so far will ring, the cities they may be, or the example.
    fn preview(&mut self) -> Result<()> {
        let [_, _, hint, ..] = self.ask.words();
        let verb = match self.ask {
            Ask::Remind(_) => "Rings",
            Ask::Timer => "Ends",
            Ask::City => return self.search(),
        };
        let Some(Answer::Remind(ahead, _) | Answer::Timer(ahead)) = self.told() else {
            set_text(self.status, hint);
            return Ok(());
        };
        let (wall, local) = (wall_now(), prayer_os::local_now());
        let at = prayer_os::read_at(wall.saturating_add(ahead), local.offset_min);
        let day = remind::day(at, wall, local.offset_min, local.ymd.0);
        let secs = (at as i64 + 60 * i64::from(local.offset_min)).rem_euclid(86_400);
        let clock = prayer_os::clock_label(secs as i32);
        set_text(self.status, &remind::comes(verb, ahead, day, &clock));
        Ok(())
    }

    /// Lists the cities the letters typed may mean, the likeliest one chosen. Nothing leaves the PC.
    fn search(&mut self) -> Result<()> {
        let line = self.line();
        if line == self.typed {
            return Ok(());
        }
        let cities = cities::find(
            &self.cities,
            &cities_os::split_accents(&line),
            self.pc,
            ROWS,
        );
        self.typed = line;
        let rows = cities.len();
        let grows = (rows > 0) != found(|found| !found.is_empty());
        FACE.with(|cell| {
            if let Some(face) = cell.borrow_mut().as_mut() {
                face.found = cities;
            }
        });
        let [_, _, hint, _, set] = self.ask.words();
        let (status, set) = if rows == 0 && unlisted(&self.typed) {
            ("Not on the list. Look online?", "Look online")
        } else {
            (hint, set)
        };
        set_text(self.status, status);
        set_text(self.set, set);
        // SAFETY: scalar messages to our own live controls, and a repaint of one.
        unsafe {
            SendMessageW(self.list, LB_SETCOUNT, Some(WPARAM(rows)), None);
            let _ = InvalidateRect(Some(self.list), None, true);
            let show = |on| if on { SW_SHOWNA } else { SW_HIDE };
            let _ = ShowWindow(self.list, show(rows > 0));
            let _ = ShowWindow(self.status, show(rows == 0));
        }
        self.select(0);
        if grows { self.relayout(true) } else { Ok(()) }
    }

    /// The city chosen in the list.
    fn row(&self) -> usize {
        // SAFETY: a scalar query of our own list box; no row is a negative one.
        let row = unsafe { SendMessageW(self.list, LB_GETCURSEL, None, None) }.0;
        usize::try_from(row).unwrap_or(0)
    }

    fn select(&self, row: usize) {
        // SAFETY: a scalar message to our own list box; a row past the last clears the choice.
        unsafe { SendMessageW(self.list, LB_SETCURSEL, Some(WPARAM(row)), None) };
    }

    fn submit(&mut self) {
        self.answer = self.told();
        self.closed = self.answer.is_some();
        if !self.closed {
            let [_, _, _, refusal, _] = self.ask.words();
            set_text(self.status, refusal);
        }
    }

    /// What the box was told, once.
    pub fn take(&mut self) -> Option<Answer> {
        self.answer.take()
    }

    pub fn closed(&self) -> bool {
        self.closed
    }

    /// Lays the box out for its monitor's scale; `list_only` when the list of cities came or went.
    fn relayout(&mut self, list_only: bool) -> Result<()> {
        let (work, mut middle) = home(self.window, self.placed, self.work);
        self.placed = true;
        // SAFETY: the owned dialog is live.
        let dpi = unsafe { GetDpiForWindow(self.window) }.max(96);
        let font = PickerFont::create(dpi, 1.0)?;
        let px = |value: f64| (value * font.scale).round() as i32;
        let listed = found(|found| !found.is_empty());
        let rows = px(ROW) * ROWS as i32;
        let height = px(200.0) + if listed { rows - px(20.0) } else { 0 };
        let (width, height) = (px(400.0).min(work.width), height.min(work.height));
        let children = [
            self.label,
            self.line,
            self.status,
            self.list,
            self.close,
            self.set,
        ];
        // SAFETY: only the owned dialog and its children are touched; resizing never activates.
        unsafe {
            for child in children {
                SendMessageW(
                    child,
                    WM_SETFONT,
                    Some(WPARAM(font.handle.0 as usize)),
                    Some(LPARAM(1)),
                );
            }
            if list_only {
                // The list opens downward: the field stays where it is.
                let mut at = RECT::default();
                GetWindowRect(self.window, &mut at)?;
                middle.1 = 2 * at.top + height;
            }
            let (x, y) = corner(work, middle, (width, height));
            SetWindowPos(
                self.window,
                None,
                x,
                y,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )?;
            let mut client = RECT::default();
            GetClientRect(self.window, &mut client)?;
            let [label, field, status, close, set] = places(client.right, client.bottom, px);
            let list = RECT {
                bottom: status.top + rows,
                ..status
            };
            SendMessageW(
                self.list,
                LB_SETITEMHEIGHT,
                None,
                Some(LPARAM(px(ROW) as isize)),
            );
            // The edit sits inside its capsule, inset as Settings' search box is.
            let line = RECT {
                left: field.left + px(10.0),
                top: field.top + px(6.0),
                right: field.right - px(10.0),
                bottom: field.bottom - px(5.0),
            };
            for (child, r) in [
                (self.label, label),
                (self.line, line),
                (self.status, status),
                (self.list, list),
                (self.close, close),
                (self.set, set),
            ] {
                SetWindowPos(
                    child,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                )?;
            }
            FACE.with(|cell| {
                if let Some(face) = cell.borrow_mut().as_mut() {
                    face.look.resize(font.handle, font.scale);
                    face.field = field;
                }
            });
            let _ = InvalidateRect(Some(self.window), None, true);
        }
        self.font = Some(font);
        Ok(())
    }
}

impl Drop for AskBox {
    fn drop(&mut self) {
        // SAFETY: sole owner; destroying the parent destroys the children before the font drops.
        unsafe {
            if let Err(error) = DestroyWindow(self.window) {
                eprintln!("Ask box cleanup: {error}");
            }
        }
        FACE.with(|cell| cell.replace(None));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_TAB;

    #[test]
    fn tab_walks_the_box_and_esc_closes_it_from_a_button() {
        let work = Bounds {
            x: 0,
            y: 0,
            width: 800,
            height: 600,
        };
        // Built for real but never shown.
        let mut window = AskBox::build(work, Ask::Remind(None), &Settings::default()).unwrap();
        // SAFETY: focus among our own hidden controls, on their thread.
        let focus = || unsafe { GetFocus() };
        // SAFETY: as above.
        let _ = unsafe { SetFocus(Some(window.line)) }; // nothing had the focus: an error
        assert_eq!(focus(), window.line);
        for next in [window.close, window.set, window.line] {
            key(&mut window, focus(), VK_TAB);
            assert_eq!(focus(), next);
        }
        let set = window.set;
        assert!(!window.closed());
        key(&mut window, set, VK_ESCAPE);
        assert!(window.closed() && window.take().is_none());
    }

    #[test]
    fn the_words_typed_say_when_they_will_ring_before_set() {
        let work = Bounds {
            x: 0,
            y: 0,
            width: 800,
            height: 600,
        };
        let mut window = AskBox::build(work, Ask::Remind(None), &Settings::default()).unwrap();
        type_in(&mut window, "call mum in 2 hours");
        assert!(said(window.status).starts_with("Rings "));
        type_in(&mut window, "call mum");
        assert_eq!(said(window.status), "In 20 min stretch. At 17:30 call mum.");
    }

    #[test]
    fn a_timer_says_when_it_will_end_and_starts_with_enter() {
        let work = Bounds {
            x: 0,
            y: 0,
            width: 800,
            height: 600,
        };
        let mut window = AskBox::build(work, Ask::Timer, &Settings::default()).unwrap();
        type_in(&mut window, "a while");
        let line = window.line;
        key(&mut window, line, VK_RETURN);
        assert_eq!(said(window.status), "Try: 40 min");
        assert!(!window.closed() && window.take().is_none());
        type_in(&mut window, "1h 30");
        assert!(said(window.status).starts_with("Ends "));
        key(&mut window, line, VK_RETURN);
        assert!(window.closed());
        assert_eq!(window.take(), Some(Answer::Timer(90 * 60)));
    }

    #[test]
    fn a_city_is_chosen_from_the_list_with_the_arrows() {
        let work = Bounds {
            x: 0,
            y: 0,
            width: 800,
            height: 600,
        };
        let mut window = AskBox::build(work, Ask::City, &Settings::default()).unwrap();
        let (line, small) = (window.line, place(&window));
        assert!(!on(window.list) && on(window.status));
        type_in(&mut window, "london");
        let names = found(|found| found.iter().map(Place::label).collect::<Vec<_>>());
        assert_eq!((names.len(), window.row()), (ROWS, 0));
        assert!(on(window.list) && !on(window.status));
        // It opens downward, and closes up again.
        let tall = place(&window);
        assert_eq!((tall.left, tall.top), (small.left, small.top));
        assert!(tall.bottom > small.bottom);
        for (down, row) in [(true, 1), (true, 2), (false, 1)] {
            key(&mut window, line, if down { VK_DOWN } else { VK_UP });
            assert_eq!(window.row(), row);
        }
        key(&mut window, line, VK_RETURN);
        let Some(Answer::City(city)) = window.take() else {
            panic!("no city");
        };
        assert_eq!(city.label(), names[1]);
        assert!(!city.zone.is_empty() && !city.detected);
        type_in(&mut window, "");
        assert_eq!(place(&window), small);
    }

    #[test]
    fn a_place_that_is_not_listed_is_offered_online() {
        let work = Bounds {
            x: 0,
            y: 0,
            width: 800,
            height: 600,
        };
        let mut window = AskBox::build(work, Ask::City, &Settings::default()).unwrap();
        type_in(&mut window, "d");
        assert_eq!(
            [window.status, window.set].map(said),
            ["Type a few letters.", "Choose"]
        );
        window.submit();
        assert!(!window.closed());
        type_in(&mut window, " Dokki ");
        assert_eq!(
            [window.status, window.set].map(said),
            ["Not on the list. Look online?", "Look online"]
        );
        window.submit();
        assert_eq!(window.take(), Some(Answer::Online("Dokki".into())));
    }

    /// The words of the box are short, and none is a question ROQA cannot take an answer to.
    #[test]
    fn the_words_are_short() {
        for ask in [
            Ask::Remind(None),
            Ask::Remind(Some(1)),
            Ask::Timer,
            Ask::City,
        ] {
            for words in ask.words() {
                assert!(words.split_whitespace().count() <= 8, "{words}");
                assert!(!words.contains(['!', '\u{2014}']), "{words}");
            }
        }
    }

    fn key(window: &mut AskBox, hwnd: HWND, key: VIRTUAL_KEY) {
        let message = MSG {
            hwnd,
            message: WM_KEYDOWN,
            wParam: WPARAM(usize::from(key.0)),
            ..Default::default()
        };
        assert!(window.message(&message).unwrap());
    }
    /// Types `words` in place of what the field held, as Windows reports it.
    fn type_in(window: &mut AskBox, words: &str) {
        set_text(window.line, words);
        let changed = MSG {
            hwnd: window.window,
            message: ACTION,
            wParam: WPARAM(LINE),
            ..Default::default()
        };
        window.message(&changed).unwrap();
    }
    fn said(control: HWND) -> String {
        let mut said = [0u16; 64];
        // SAFETY: only our own hidden control's text, into a bounded slice.
        let length = unsafe { GetWindowTextW(control, &mut said) };
        String::from_utf16_lossy(&said[..length as usize])
    }
    /// Whether a control of the hidden box would show.
    fn on(control: HWND) -> bool {
        // SAFETY: a scalar query of our own live control.
        (unsafe { GetWindowLongPtrW(control, GWL_STYLE) } as u32) & WS_VISIBLE.0 != 0
    }
    fn place(window: &AskBox) -> RECT {
        let mut at = RECT::default();
        // SAFETY: a scalar query of our own hidden window.
        unsafe { GetWindowRect(window.window, &mut at) }.unwrap();
        at
    }

    #[test]
    fn laying_out_again_keeps_the_box_where_it_was_dragged() {
        let work = Bounds {
            x: 0,
            y: 0,
            width: 800,
            height: 600,
        };
        let mut window = AskBox::build(work, Ask::Remind(None), &Settings::default()).unwrap();
        // SAFETY: only our hidden test window moves, without activation.
        unsafe {
            let keep = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
            SetWindowPos(window.window, None, 40, 30, 0, 0, keep).unwrap();
        }
        let before = place(&window);
        window.relayout(false).unwrap();
        assert_eq!(place(&window), before);
    }

    #[test]
    fn parts_sit_on_the_spacing_grid() {
        let [label, field, status, close, set] = places(384, 161, |v| v as i32);
        assert_eq!((label.left, label.top, label.bottom), (16, 16, 36));
        assert_eq!((field.top, field.bottom, field.right), (44, 76, 368));
        // The hint is one line, 8 under the field.
        assert_eq!((status.top, status.bottom), (84, 104));
        // Cancel then Set, right-aligned on the 16 margin, 8 apart, both 32 high.
        assert_eq!(set.right, 384 - 16);
        assert_eq!(set.left - close.right, 8);
        assert_eq!(
            (close.bottom - close.top, set.bottom, set.top),
            (32, 145, 113)
        );
        assert!(status.bottom <= set.top);
    }
}
