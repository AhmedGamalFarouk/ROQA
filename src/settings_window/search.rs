use super::*;
use hotkeys::Combo;
use std::rc::Rc;

impl Results {
    pub fn height(&self) -> i32 {
        self.row * self.hits.len().max(1) as i32 + self.pad * 2
    }

    pub fn click(&self, window: HWND, y: i32) -> Option<(usize, isize)> {
        if self.window != window {
            return None;
        }
        let index = usize::try_from(y - self.pad).ok()? / self.row as usize;
        (index < self.hits.len()).then_some((index, self.revision))
    }

    pub fn paint(&self, dc: HDC, width: i32, dirty: RECT, paint: &Paint) {
        let px = |dip| (f64::from(dip) * paint.scale).round() as i32;
        let panel = RECT {
            left: 0,
            top: self.pad,
            right: width,
            bottom: self.height() - self.pad,
        };
        batch_gdi(dc, dirty, |batch| {
            batch.round(panel, px(16), swap(paint.pal.card), swap(paint.pal.card));
            if self.active < self.hits.len() {
                let top = self.pad + self.active as i32 * self.row;
                let mid = top + self.row / 2;
                batch.round(
                    RECT {
                        left: px(4),
                        top: top + px(3),
                        right: width - px(4),
                        bottom: top + self.row - px(3),
                    },
                    px(12),
                    swap(paint.pal.sel),
                    swap(paint.pal.sel),
                );
                let dot = swap(paint.pal.accent);
                batch.round(
                    RECT {
                        left: px(13),
                        top: mid - px(3),
                        right: px(19),
                        bottom: mid + px(3),
                    },
                    px(3),
                    dot,
                    dot,
                );
            }
        });
        if self.hits.is_empty() {
            // SAFETY: the paint handler owns the live DC and fonts for this call.
            unsafe {
                SelectObject(dc, paint.font.into());
                write(
                    dc,
                    "No settings found.",
                    RECT {
                        left: px(14),
                        ..panel
                    },
                    paint.pal.dim,
                    DT_LEFT | DT_NOPREFIX,
                );
            }
        }
        for (index, hit) in self.hits.iter().enumerate() {
            let top = self.pad + index as i32 * self.row;
            if top + self.row <= dirty.top || top >= dirty.bottom {
                continue;
            }
            let label = RECT {
                left: px(28),
                top: top + px(7),
                right: width - px(12),
                bottom: top + px(if self.wrap { 43 } else { 26 }),
            };
            let path = RECT {
                top: label.bottom,
                bottom: top + self.row - px(6),
                ..label
            };
            // SAFETY: the paint handler owns the live DC and fonts for this call.
            unsafe {
                SelectObject(dc, paint.bold.into());
                draw_line(dc, &hit.label, label, paint.pal.text, self.wrap);
                SelectObject(dc, paint.display_meta.into());
                draw_line(dc, &hit.path, path, paint.pal.dim, self.wrap);
            }
        }
    }
}

unsafe fn draw_line(dc: HDC, text: &str, mut rect: RECT, colour: u32, wrap: bool) {
    let flags = DT_LEFT | DT_NOPREFIX | DT_END_ELLIPSIS;
    // SAFETY: the caller supplies the live paint DC; the text and rectangle are local.
    unsafe {
        if !wrap {
            write(dc, text, rect, colour, flags);
        } else {
            let mut words: Vec<_> = text.encode_utf16().collect();
            let reading = if GetLayout(dc) & LAYOUT_RTL.0 != 0 {
                DT_RTLREADING
            } else {
                DRAW_TEXT_FORMAT(0)
            };
            SetTextColor(dc, rgb(colour));
            DrawTextW(dc, &mut words, &mut rect, flags | reading | DT_WORDBREAK);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches(query: &str, devices: &[String]) -> Rc<[Hit]> {
        super::matches(query, devices, &hotkeys::DEFAULTS)
    }

    #[test]
    fn exact_labels_beat_label_terms_and_path_matches() {
        assert_eq!(rank("sound", &["sound"], "Sound", ["", "", ""]), Some(0));
        assert_eq!(
            rank("sound", &["sound"], "Finish sound", ["", "", ""]),
            Some(1)
        );
        assert_eq!(
            rank("sound", &["sound"], "Play", ["Prayer", "", "Sound"]),
            Some(2)
        );
    }

    #[test]
    fn terms_match_across_fields_but_not_in_captions() {
        let hits = matches("TIMER finish", &[]);
        assert!(hits.iter().any(|hit| hit.label == "Finish sound"));
        assert!(matches("recordings", &[]).is_empty());
    }

    #[test]
    fn answers_to_a_question_are_not_offered_before_it_is_asked() {
        for word in ["cancel", "restore", "clear", "keep", "delete"] {
            for id in [PLOG_KEEP, PLOG_RESTORE, PLOG_CLEAR_KEEP, PLOG_CLEAR_YES] {
                let found = matches(word, &[]);
                assert!(
                    found.iter().all(|hit| hit.target != Target::Setting(id)),
                    "{word} {id:#x}"
                );
            }
        }
    }

    #[test]
    fn hook_rows_are_found_by_their_agent_name() {
        for (word, id) in [("cursor", AGENT_BTN + 4), ("codex hook", AGENT_BTN + 1)] {
            assert!(
                matches(word, &[])[0].target == Target::Setting(id),
                "{word}"
            );
        }
        assert!(
            matches("tab order", &[])
                .iter()
                .any(|hit| hit.label == "Media tab")
        );
    }

    #[test]
    fn a_way_to_another_page_is_not_a_setting() {
        for word in ["weather", "lyrics", "limits", "updates", "general", "notch"] {
            let found = matches(word, &[]);
            assert!(!found.is_empty(), "{word}");
            assert!(
                found
                    .iter()
                    .all(|hit| !matches!(hit.target, Target::Setting(id) if is_link(id))),
                "{word}"
            );
        }
    }

    #[test]
    fn renamed_rows_are_still_found_by_their_old_names() {
        for (query, setting) in [
            ("maximum visible widgets", WIDGET_LIMIT),
            ("group widgets", DOCK_GROUP),
            ("weather widgets", WIDGET_FIRST),
            ("protect notice dismissal", NGRACE),
            ("caps lock pill", CAPS_PILL),
            ("show desktop pill", DBTN + 3),
            ("disk tile", DISKD),
            ("hotkeys mute", HOTKEY + 4),
            ("add all hooks", ADD_ALL),
            ("claude code hook", AGENT_BTN),
            ("pin to move", PIN),
            ("move pin later", EARLIER),
            ("diagnostics", DIAGNOSTICS),
            ("report a bug", PROBLEM),
            ("release notes", NEWS),
            ("qr code", TIP + 2),
        ] {
            assert!(
                matches(query, &[])
                    .iter()
                    .any(|hit| hit.target == Target::Setting(setting)),
                "{query}"
            );
        }
    }

    #[test]
    fn the_notch_shortcut_row_is_found_by_its_words() {
        let hits = matches("open or close the notch", &[]);
        assert!(
            hits.first()
                .is_some_and(|hit| hit.label == "Open or close the notch")
        );
    }

    #[test]
    fn display_results_follow_device_identity_not_tile_number() {
        let devices = [String::from("first"), String::from("second")];
        let before = matches("display 2", &devices);
        let after = matches("display 1", &devices[1..]);
        assert!(before[0].target == after[0].target);
        assert!(matches("monitor 2", &devices)[0].target == before[0].target);
        assert!(matches("second", &devices).is_empty());
    }

    #[test]
    fn everyday_names_and_shortcuts_find_the_intended_control() {
        for (query, setting) in [
            ("clipboard history", CLIP),
            ("light mode", THEME),
            ("color", MATCH_ACCENT),
            ("dock auto hide", DOCK_HIDE),
            ("notch autohide", NOTCH_HIDE),
            ("Ctrl+Alt+M", HOTKEY + 4),
            ("ocr", HOTKEY + 5),
        ] {
            assert!(
                matches(query, &[])
                    .first()
                    .is_some_and(|hit| hit.target == Target::Setting(setting)),
                "{query}"
            );
        }
    }
}

pub(super) const EDIT: usize = 96;
pub(super) const OPEN: u32 = WM_APP + 67;
const LIMIT: usize = 128;

thread_local! {
    static COMPOSING: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
}

pub(super) fn composing(edit: HWND) -> bool {
    COMPOSING.with(|current| current.get() == edit)
}

unsafe extern "system" fn edit_proc(
    edit: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    match message {
        WM_IME_STARTCOMPOSITION => COMPOSING.with(|current| current.set(edit)),
        WM_IME_ENDCOMPOSITION | WM_NCDESTROY if composing(edit) => {
            COMPOSING.with(|current| current.set(HWND::default()));
        }
        _ => {}
    }
    if message == WM_PAINT && wparam.0 == 0 {
        let mut paint = PAINTSTRUCT::default();
        // SAFETY: BeginPaint/EndPaint bracket this live edit's DC, which its own procedure takes in wparam.
        unsafe {
            let dc = BeginPaint(edit, &mut paint);
            let result = search_paint(edit, dc, lparam);
            let _ = EndPaint(edit, &paint);
            return result;
        }
    }
    if message == WM_PAINT {
        return search_paint(edit, HDC(wparam.0 as *mut _), lparam);
    }
    // SAFETY: forwards the native subclass message unchanged.
    unsafe { DefSubclassProc(edit, message, wparam, lparam) }
}

/// The edit, then its cue, on the one paint DC: a DC of the cue's own made the double-buffered dialog paint again
/// without end.
fn search_paint(edit: HWND, dc: HDC, lparam: LPARAM) -> LRESULT {
    // SAFETY: the native procedure of the live edit paints on the DC given in wparam.
    let result = unsafe { DefSubclassProc(edit, WM_PAINT, WPARAM(dc.0 as usize), lparam) };
    cue(edit, dc);
    result
}

/// The empty field's cue in Settings ink: the native cue banner is a fixed grey that Classic cannot read.
fn cue(edit: HWND, dc: HDC) {
    // SAFETY: a scalar length query of the live edit.
    if unsafe { GetWindowTextLengthW(edit) } != 0 {
        return;
    }
    PAINT.with(|cell| {
        let Ok(guard) = cell.try_borrow() else { return };
        let Some(p) = guard.as_ref() else { return };
        let mut at = RECT::default();
        // SAFETY: the live edit, the DC of its current paint and a local rectangle.
        unsafe {
            SendMessageW(
                edit,
                EM_GETRECT,
                None,
                Some(LPARAM(&mut at as *mut RECT as isize)),
            );
            let previous = SelectObject(dc, p.font.into());
            SetBkMode(dc, TRANSPARENT);
            let ink = if p.pal.contrast {
                p.pal.text
            } else {
                p.pal.dim
            };
            write(dc, "Search settings", at, ink, DT_LEFT | DT_NOPREFIX);
            SelectObject(dc, previous);
        }
    });
}

#[derive(PartialEq, Eq)]
enum Target {
    Setting(usize),
    Display(String),
}

struct Hit {
    target: Target,
    label: String,
    location: [&'static str; 3],
    path: String,
}

#[derive(Default)]
pub(super) struct Search {
    pub edit: HWND,
    pub body: HWND,
    query: String,
    saved_scroll: Option<(i32, i32)>,
    hits: Rc<[Hit]>,
    active: usize,
    revision: isize,
}

pub(super) struct Results {
    pub window: HWND,
    hits: Rc<[Hit]>,
    active: usize,
    revision: isize,
    row: i32,
    pad: i32,
    wrap: bool,
}

fn rank(query: &str, terms: &[&str], label: &str, path: [&str; 3]) -> Option<u8> {
    let label = label.to_lowercase();
    if label == query {
        return Some(0);
    }
    if terms.iter().all(|term| label.contains(term)) {
        return Some(1);
    }
    let path = path.map(str::to_lowercase);
    terms
        .iter()
        .all(|term| label.contains(term) || path.iter().any(|part| part.contains(term)))
        .then_some(2)
}

fn matches(query: &str, devices: &[String], keys: &[Combo; hotkeys::COUNT]) -> Rc<[Hit]> {
    let query = query.to_lowercase();
    let terms: Vec<_> = query.split_whitespace().collect();
    let mut hits = Vec::new();
    for (at, page) in PAGES.iter().enumerate() {
        let route = ROUTES[usize::from(page.route)].name;
        for (index, card) in page.cards.iter().enumerate() {
            let location = [route, page.name, card.label];
            let mut add = |target, label: &str, aliases: &str| {
                if let Some(rank) = rank(&query, &terms, label, location).or_else(|| {
                    (!aliases.is_empty())
                        .then(|| rank(&query, &terms, &format!("{label} {aliases}"), location))
                        .flatten()
                }) {
                    hits.push((
                        rank,
                        Hit {
                            target,
                            label: label.to_owned(),
                            location,
                            path: String::new(),
                        },
                    ));
                }
            };
            let told = |row: &&Row| row.kind != Kind::Note || !row.caption.is_empty();
            for row in card.rows.iter().filter(told) {
                // Answers to a row's question, the second of two buttons and the ways to other pages.
                if is_link(row.id)
                    || matches!(
                        row.id,
                        LATER
                            | BACKUP_CANCEL
                            | BACKUP_APPLY
                            | BACKUP_REFRESH
                            | BACKUP_UNDO
                            | BACKUP_KEEP
                            | RESET_KEEP
                            | RESET_YES
                            | REMOVE_DATA
                            | REMOVE_KEEP
                            | REMOVE_YES
                            | PLOG_KEEP
                            | PLOG_RESTORE
                            | PLOG_CLEAR_KEEP
                            | PLOG_CLEAR_YES
                    )
                {
                    continue;
                }
                let aliases = match row.id {
                    THEME => {
                        "dark light mode lampblack paper indigo walnut verdigris vellum water classic midnight ember moss frosted tint liquid glass"
                    }
                    MATCH_ACCENT => "color",
                    AUTOSTART => "launch login sign in",
                    REMOVE => "uninstall delete",
                    HIDE_CAPTURE => "capture screenshot streaming",
                    FSHIDE => "fullscreen",
                    DOCK_HIDE | NOTCH_HIDE => "autohide auto hide",
                    DOCK_MAG => "zoom magnification",
                    DOCK_RESERVE => "work area maximize",
                    id if id == DBTN + 4 => {
                        "wifi internet online volume sound audio mixer speakers brightness battery"
                    }
                    CLIP => "clipboard history",
                    PCFG..=191 => "pomodoro",
                    PIN | EARLIER => "pin order later reorder",
                    SYSBAR => "cpu ram memory disk network",
                    PILLPRAY => "salah pill clock time countdown",
                    EYES => "mascot eyes face character",
                    MASCOT_HOME => "mascot eyes face character home",
                    WATER => "hydration drink",
                    UNITS => "fahrenheit celsius temperature",
                    PSOUND => "adhan azan",
                    ASR => "hanafi shafi madhab school juristic",
                    id if id == HOTKEY + 5 => "hotkeys ocr",
                    HOTKEY..=226 => "hotkeys",
                    BACKUP_IMPORT => "backup export import restore settings pins",
                    BACKUP_EXPORT => "backup export settings pins",
                    PTRACK | PTLEAD | PTSTREAK => "prayer tracker habit record log calendar",
                    PLOG_EXPORT | PLOG_IMPORT | PLOG_CLEAR => {
                        "prayer history tracker backup export restore"
                    }
                    GUIDE_SHOW => "replay hello guide",
                    NEWS => "release notes changelog version",
                    PROBLEM => "bug issue feedback help github",
                    CITY | PLOC => "location place weather prayer",
                    LICENCES => "license third party credits",
                    CLICK_THRU | CLICK_KEY => "click through hold key alt ctrl shift transparent",
                    // Names these rows had before.
                    WIDGET_LIMIT => "maximum visible widgets",
                    WIDGET_FIRST..=316 | DOCK_GROUP | GROUP_STYLE | GROUP_OPEN => "widgets",
                    NGRACE => "protect notice dismissal",
                    CAPS_PILL | PILLLOW => "pill",
                    DISKD => "disk tile drive",
                    id if id == DBTN + 3 => "pill",
                    ADD_ALL => "add all hooks",
                    DIAGNOSTICS => "diagnostics file",
                    _ => "",
                };
                let target = Target::Setting(row.id);
                match row.kind {
                    // The agents' buttons all read "Connect": the agent's name tells them apart.
                    _ if matches!(row.id, AGENT_BTN..=221 | ASK_BTN) => {
                        add(target, &format!("Connect {}", row.title), "add hook");
                    }
                    _ if (HOTKEY..HOTKEY + 6).contains(&row.id) => {
                        let group = row.id - HOTKEY;
                        let keys = keys[group].words(group);
                        add(target, row.title, &format!("{keys} {aliases}"));
                    }
                    Kind::Note => add(target, row.title, row.caption),
                    Kind::Btn(words) if row.title.is_empty() => add(target, words, aliases),
                    Kind::Btn(words) => add(target, row.title, &format!("{words} {aliases}")),
                    _ => add(target, row.title, aliases),
                }
            }
            if at == 0 && index == DISPLAYS_CARD {
                for (index, device) in devices.iter().enumerate() {
                    add(
                        Target::Display(device.clone()),
                        &format!("Display {}", index + 1),
                        "monitor screen",
                    );
                }
            }
        }
    }
    hits.sort_by_key(|(rank, _)| *rank);
    for index in 0..hits.len() {
        let hit = &hits[index].1;
        let [route, tab, group] = hit.location;
        let repeated = hits.iter().any(|(_, other)| {
            other.target != hit.target
                && other.label == hit.label
                && other.location[..2] == hit.location[..2]
        });
        hits[index].1.path = [route, tab, if repeated { group } else { "" }]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" / ");
    }
    hits.into_iter().map(|(_, hit)| hit).collect()
}

impl Search {
    pub fn is_open(&self) -> bool {
        self.saved_scroll.is_some()
    }

    pub fn results(&self, scale: f64, wrap: bool) -> Option<Results> {
        let px = |dip| (f64::from(dip) * scale).round() as i32;
        self.is_open().then(|| Results {
            window: self.body,
            hits: Rc::clone(&self.hits),
            active: self.active,
            revision: self.revision,
            row: px(if wrap { 76 } else { 52 }),
            pad: px(4),
            wrap,
        })
    }
}

impl SettingsWindow {
    pub(super) fn build_search(&mut self) -> Result<()> {
        self.search.edit = control(
            self.window,
            w!("Edit"),
            "",
            EDIT,
            ES_AUTOHSCROLL as u32 | WS_GROUP.0,
            WINDOW_EX_STYLE(0),
        )?;
        // SAFETY: our new edit owns the subclass.
        unsafe {
            SetWindowSubclass(self.search.edit, Some(edit_proc), 1, 0).ok()?;
            SendMessageW(self.search.edit, EM_SETLIMITTEXT, Some(WPARAM(LIMIT)), None);
        }
        Ok(())
    }

    pub(super) fn search_changed(&mut self) -> Result<()> {
        let typed = text(self.search.edit, LIMIT + 1);
        let query = typed.trim();
        if query == self.search.query {
            return Ok(());
        }
        if query.is_empty() {
            self.leave_search(false)?;
        } else {
            scroll::release();
            if !self.search.is_open() {
                self.search.saved_scroll = Some((self.scroll, self.wheel_remainder));
                self.select_route();
            }
            self.search.query = query.to_owned();
            self.wheel_remainder = 0;
            self.refresh_search(false);
        }
        self.layout()
    }

    pub(super) fn refresh_search(&mut self, preserve: bool) {
        if !self.search.is_open() {
            return;
        }
        let target = self
            .search
            .hits
            .get(self.search.active)
            .filter(|_| preserve);
        let keys = &self.current.hotkey_keys;
        let hits = matches(&self.search.query, &self.devices, keys);
        let next = target.and_then(|old| hits.iter().position(|hit| hit.target == old.target));
        if next.is_none() {
            self.scroll = 0;
        }
        self.search.active = next.unwrap_or(0);
        self.search.hits = hits;
        self.search.revision = self.search.revision.wrapping_add(1);
    }

    pub(super) fn leave_search(&mut self, clear_edit: bool) -> Result<()> {
        if let Some((scroll, wheel)) = self.search.saved_scroll.take() {
            scroll::release();
            self.scroll = scroll;
            self.wheel_remainder = wheel;
            self.search.query.clear();
            self.search.hits = Rc::default();
            self.select_route();
        }
        if clear_edit && !text(self.search.edit, LIMIT + 1).is_empty() {
            set_text(self.search.edit, "")?;
        }
        Ok(())
    }

    pub(super) fn move_search(&mut self, down: bool) -> Result<()> {
        self.search_changed()?;
        let active = if down {
            (self.search.active + 1).min(self.search.hits.len().saturating_sub(1))
        } else {
            self.search.active.saturating_sub(1)
        };
        if active != self.search.active {
            self.search.active = active;
            PAINT.with(|cell| {
                if let Some(results) = cell
                    .borrow_mut()
                    .as_mut()
                    .and_then(|paint| paint.results.as_mut())
                {
                    results.active = active;
                }
            });
            self.reveal_search()?;
            // SAFETY: our own live result window.
            unsafe {
                let _ = InvalidateRect(Some(self.search.body), None, true);
            }
        }
        Ok(())
    }

    pub(super) fn reveal_search(&mut self) -> Result<()> {
        let row = PAINT.with(|cell| {
            let paint = cell.borrow();
            let results = paint.as_ref()?.results.as_ref()?;
            (!results.hits.is_empty()).then_some((results.pad, results.row))
        });
        if let Some((pad, row)) = row {
            let top = pad + self.search.active as i32 * row;
            let view = self.frame.viewport.bottom - self.frame.viewport.top;
            let offset = keyboard::into_view(top - self.scroll, top + row - self.scroll, view, pad);
            self.jump(self.scroll + offset)?;
        }
        Ok(())
    }

    /// The control a result leads to: the one that stands in the row while the row's own is hidden.
    pub(super) fn search_id(&self, id: usize) -> usize {
        match id {
            BACKUP_IMPORT | BACKUP_EXPORT if self.extras.backup.preview => BACKUP_CANCEL,
            BACKUP_IMPORT if self.extras.backup.undo => BACKUP_UNDO,
            UPD_BTN if self.extras.update.1.is_empty() => UPDCHK,
            PLOG_IMPORT if self.extras.log.question.is_some() => PLOG_KEEP,
            PLOG_CLEAR if self.extras.clearing => PLOG_CLEAR_KEEP,
            RESET if self.extras.reset => RESET_KEEP,
            REMOVE if self.extras.visible(REMOVE_KEEP) => REMOVE_KEEP,
            _ => id,
        }
    }

    pub(super) fn open_search_hit(&mut self, click: Option<(usize, isize)>) -> Result<()> {
        self.search_changed()?;
        let index = match click {
            Some((index, revision)) if revision == self.search.revision => index,
            Some(_) => return Ok(()),
            None => self.search.active,
        };
        let Some(hit) = self.search.hits.get(index) else {
            return Ok(());
        };
        let id = match &hit.target {
            Target::Setting(id) => Some(*id),
            Target::Display(device) => self
                .devices
                .iter()
                .position(|present| present == device)
                .map(|index| MONITOR + index),
        };
        let id = id.map(|id| self.search_id(id));
        let Some((page, focus, words)) = id
            .and_then(|id| self.items.iter().find(|item| item.id == id))
            .map(|item| (usize::from(item.page), item.h, item.label))
        else {
            self.refresh_search(true);
            return self.layout();
        };
        self.show_page(page)?;
        // SAFETY: these controls belong to the live page and focus does not invoke them.
        unsafe {
            let focus_to =
                if windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(focus).as_bool() {
                    focus
                } else if !self.tabs[page].0.is_null() {
                    self.tabs[page]
                } else if self.frame.compact {
                    self.nav
                } else {
                    self.side
                };
            let _ = SetFocus(Some(focus_to));
        }
        // A row that only tells something has no control to focus.
        self.reveal_control(if focus.is_invalid() { words } else { focus })
    }
}
