# Settings: one job per page

Design handoff, 2026-12-06. Authority: AGENTS.md, `cook/brand/BRAND.md`, `cook/design/settings-redesign.md` (frame, tokens, keyboard and scroll contract stay as written there). Four changes, no new setting, thread, timer, window or dependency. Stills in `settings-split/` are static mocks (`mock_stills.py` reuses the settings-redesign helper), not captures.

## 1. Split the two shared destinations

**What the user sees.** "Timers & water" and "Limits & agents" each did two jobs behind local tabs. They become four destinations, so the rail reads as a list of things ROQA does. 12 destinations, one rail column, no rail scroll at the 880 × 680 default.

| # | Destination | Caption (rail heading) | Glyph | Local tabs |
|---|---|---|---|---|
| 0 | General | Where ROQA shows up. | Gear | none |
| 1 | Appearance | Make ROQA feel like yours. | Sliders | none |
| 2 | Dock | Choose what stays close. | TaskView | Layout, Buttons, Widgets, Apps |
| 3 | Notch | Choose what your notch shows. | Notch | Basics, Tabs and tiles |
| 4 | **Timers** | Timers and focus rounds. | Timer | Timer, Pomodoro |
| 5 | **Water** | Drink reminders through your day. | Glass (existing dock-tile glyph) | none |
| 6 | Weather | Set your location and units. | PartlyCloudy | none |
| 7 | Prayer | Tune prayer times and reminders. | Prayer | none |
| 8 | **Limits** | See your AI usage limits. | Limits | none |
| 9 | **Agents** | Show when coding agents work. | **Prompt** (new) | none |
| 10 | Hotkeys | Choose which shortcuts ROQA uses. | Keys | none |
| 11 | About | Version, backups and defaults. | Info | none |

- Rejected: folding Hotkeys into General to stay at 11. Shortcuts are their own job and searched by that name. Rejected: blank gaps between rail groups; the rail is a fixed-height owner-draw list and gaps would mean variable rows for little gain.
- **Prompt glyph** (one new outline glyph, `src/graphics/glyphs.rs`): 20 grid, stroke 1.75, round caps. Capsule-cornered screen (2,4)–(18,16) r3, chevron (6,8)→(8,10)→(6,12), underscore (10,12)→(14,12). Ink n7, accent when selected, like every rail glyph.
- **Rail geometry (unchanged per row):** list top y 62, row 44 (capsule 40, inset 12, glyph 20, gap 10, selection dot 6). 12 rows end at y 590. Raise the rail threshold from 720 × 584 to **720 × 600** DIP (10 DIP breathing under the last row); below it the existing compact picker takes over.
- Timers keeps two local tabs, so its heading band is unchanged. Water, Limits and Agents are single pages (no tabs band, viewport from y 84).
- Water's one Lamp action stays "I drank a glass"; Timers keeps Start timer and Start / pause, one per tab.

### Route and row moves (for `routes.rs` `spec()` and `ROUTES`)

`ROUTES` grows 10 → 12. Route indices change from 4 up; no row id changes value.

| Rows | Old route / page | New route / page |
|---|---|---|
| `SOUND, TIMER, START` | 4 Timers & water / Timer | 4 Timers / Timer |
| `PCFG+0..3, PSTART, PSKIP` | 4 / Pomodoro | 4 Timers / Pomodoro |
| `WATER, WCFG+0..4, WDRANK` | 4 / Water | **5 Water** / single page (name `""`), cards Reminders, Today |
| `DETECT, CITY, UNITS` | 5 Weather | 6 Weather |
| `PRAYER … PTEST` | 6 Prayer | 7 Prayer |
| `TAB+5, LIMGROUP, LIMCODEX, LIMAGY, LIMSNIP, LIMCOPY` | 7 Limits & agents / Limits | **8 Limits** / single page (name `""`), cards Dock, Permissions, Claude Code |
| `AGENT_ON, ADD_ALL, AGENT_BTN+0..6, ASK_BTN` | 7 / Agent status | **9 Agents** / single page (name `""`), card Hooks |
| `HOTKEY+0..5` | 8 Hotkeys | 10 Hotkeys |
| About rows | 9 About | 11 About (contents change, see 2 and 4) |
| `GUIDE_SHOW, GUIDE_TRY, GUIDE_SKIP, GUIDE_BACK, GUIDE_NEXT` (+ note `GUIDE_TEXT`) | 0 General / Get started | removed from General (see 2) |
| `GUIDE_SHOW` | 0 General | 11 About / ROQA card, after `UPD_BTN` |
| `RESET_KEEP`, `RESET_YES` (new, ids `0x228`, `0x229` in `sohrus.rs`) | n/a | 11 About / Reset card, after `RESET` |

New `spec()` (in order):
```
General   DOCK, NOTCH, AUTOSTART, HIDE_CAPTURE, FSHIDE, RSOUNDS, CLICK_THRU, CLICK_KEY
Appearance, Dock, Notch          unchanged
Timers    SOUND, TIMER, START, PCFG+0..3, PSTART, PSKIP
Water     WATER, WCFG+0..4, WDRANK
Weather, Prayer                  unchanged
Limits    TAB+5, LIMGROUP, LIMCODEX, LIMAGY, LIMSNIP, LIMCOPY
Agents    AGENT_ON, ADD_ALL, AGENT_BTN+0..6, ASK_BTN
Hotkeys                          unchanged
About     UPDCHK, UPD_BTN, GUIDE_SHOW, BACKUP_UNDO, BACKUP_KEEP, BACKUP_EXPORT, BACKUP_IMPORT,
          BACKUP_CANCEL, BACKUP_REFRESH, BACKUP_APPLY, DIAGNOSTICS, RESET, RESET_KEEP, RESET_YES
```
Total mapped controls: 141 − 5 (guide) + 1 (`GUIDE_SHOW` in About) + 2 (reset pair) = **139**. Other tests that hard-code the old shape: `view.rs` (`frame(720, 584 …)` asserts and the sizes list), `window_tests.rs` (`sample(720, 584)` ×3, `show_route` indices used there are 0–2 and stay valid). `mock_stills.py` in settings-redesign keeps its old ROUTES (history).

## 2. First-run guide leaves Settings

**What the user sees.** A new install no longer opens Settings. The notch greets them on its own (`first-run-greeting.md`), and that hello now carries the guide's notch and Shelf steps. Skip, Back and Next become the notch's own gestures: doing the thing moves on (Next), a click on the line moves on, Esc ends it (Skip). Back is dropped: each line waits for the user, so nothing is missed. Still: `settings-split/first-run-notch.png`.

| step | pill line | moves on when |
|---|---|---|
| 1 | `Hover to open me.` (open-by-click users: `Click me to open.`) | the notch opens |
| 2 | `Pick a tab to switch.` | a tab is chosen, or the notch closes |
| 3 | `Drop a file to keep it.` | a file lands on the Shelf (`add_shelf_files`), or the notch closes; skipped when the Shelf tab is off |
| 4 | `Right-click for more.` | it has shown once (5 s hold, or any click) |

- Surface: the existing plain notice on the notch pill (capsule h 30, eyes 9.5 × 18 base at pill scale, text caption 12/600 ink on body). No dots, counter, arrow or accent bar.
- Motion: notice in and out on **slide** (240 ms); eyes play the existing `HELLO` on **pop** (360 ms) at line 1 only. Nothing loops. Fast motion ×0.6, no overshoot.
- Displays step: dropped. Every monitor shows ROQA by default, and line 4 leads to the menu that holds Settings.
- Never over a full-screen app; queues behind a held timer, prayer or device notice (merge, never replace). Shown on the notch of the monitor where ROQA's window is, never assumed primary.
- **Replay:** About › ROQA gets one button, `GUIDE_SHOW` relabelled **Replay the hello** (button 150 wide), caption empty. Pressing it queues the hello; footer says `The hello plays when Settings closes.` It does not change `greeted`/`guide_seen`.
- Removed from Settings: `GUIDE_TEXT, GUIDE_TRY, GUIDE_SKIP, GUIDE_BACK, GUIDE_NEXT`, the Get started card, `Extras::guide`/`guide_target`, `start_guide`, `refresh_guide`, `set_guide_target`, `focus_notch_switch`, `focus_displays`, `ExtraAction::GuideSeen`, the guide groups in `place.rs`, its `search.rs` words (keep "replay hello guide" for `GUIDE_SHOW`), `GUIDE_NEXT` in the `draw.rs` primary list. Host: `start_first_guide` stops opening Settings and instead marks the guide seen and starts the greeting; `guide_try`, `guide_surface`, `sync_guide_target` go.
- Store: `guide_seen` stays as written today (upgrade compatibility); a first run writes it at once.

## 3. Rows that depend on a switch say why

**What the user sees.** A row whose control has no effect right now is greyed, and its caption line is replaced by one short reason. The row keeps its height: every dependent row has a normal caption, so the swap never moves the page. Stills: `general-dependent-classic.png`, `prayer-dependent-light.png`, `agents-classic.png`.

| Row | Greyed when | Normal caption | Reason (replaces caption) |
|---|---|---|---|
| Click-through key `CLICK_KEY` | `CLICK_THRU` off | The key you hold. | Turn on Click through above. |
| Hover wait `NWAIT` | open by click | How long before it opens. | Only when opening by hover. |
| Protect notice dismissal `NGRACE` | open by click | Keeps hover closed for 1.8 seconds. | Only when opening by hover. |
| Finish sound `SOUND` | `RSOUNDS` off | Play a sound when a timer ends. | Reminder sounds are off in General. |
| Pause media at prayer time `PPAUSE` | Media tab (`TAB+0`) off | Media stays paused until you resume. | Turn on the Media tab first. |
| Test sound `PTEST` | Prayer sound is Silent | Plays even when Reminder sounds is off. | Choose a sound to test. |
| Agent Add hook `AGENT_BTN+n` | not installed (already disabled) | the agent's name | `<agent name>. Not installed.` |

- Look: label 13/18 semibold at the **disabled** ink tier (0.30); reason 12/16 at **secondary** tier (0.62, ≥4.5:1, it must stay readable); control fill `off` with disabled ink (the existing `draw_push` disabled path); a switch shows the `off` track with the knob at disabled ink. No glyph, no accent, no outline.
- Behaviour: the stored value is kept and shown, never cleared. The control is skipped by Tab (existing rule). If it held focus when it greyed, focus moves to the switch that greyed it (the `pin_buttons` pattern). Instant swap; Settings pages never animate (settings-redesign rule).
- Rule for later rows: grey only a control that is truly inert now; a setting that is merely saved for later (water hours while reminders are off, prayer method while reminders are off) stays live.
- Rejected: clicking the reason to jump to its switch. It would add a hit target outside the Tab order; the reason already names where.

## 4. Reset confirm and the backup "what changes" line

**Reset** (replaces `MessageBoxW` Yes/No at `settings_window.rs` `(RESET, _)`). Stills: `about-reset-confirm-classic.png`, `about-after-reset-classic.png`.
- Idle row: label **Reset settings**, caption `Your pins stay.`, button `Reset settings` (150 wide, neutral).
- Pressed: the same row, in place, no window. Caption becomes `Reset every setting? Pins stay.`; the button is replaced by a two-button line, **Keep** then **Reset**, each 84 × 32, gap 8, trailing edge aligned (the existing shared-line layout used by Cancel | Import). Both neutral fill; no Lamp on a destructive action. Focus lands on **Keep** (safe default, as `MB_DEFBUTTON2` was).
- Keep, Esc, a route change or closing Settings: back to idle, focus on `Reset settings`. Esc cancels the confirm before it can close Settings (innermost first, settings-redesign rule).
- Reset: runs the existing `reset()`, back to idle, focus on `Reset settings`, footer `Settings reset. Your pins stayed.` (held until the next status).
- Other `MessageBoxW` uses (`ask` for hooks, `notify`) are out of scope and stay.

**Backup import line.** In preview, the `BACKUP_APPLY` row gets a caption that says what Import does, read before the button:
- settings and pins differ: `Changes 12 settings and your pins.`
- settings only: `Changes 12 settings.` (1: `Changes 1 setting.`)
- pins only: `Changes your pins only.`
- nothing: `Nothing to change.` (Import already disabled)
- stale preview: `Refresh to see what changes.`
Count = the `changed` count `backup::Preview::details` already computes; "pins" = any of pins, folders or hidden apps differ. The full Now / Backup list stays in the preview note, unchanged.

## Sizes (DIP, existing ladder only)
Rail row 44 (capsule 40), glyph 20, dot 6. Row 42 one line / 52 two lines. Label 13/18 600, caption 12/16, group heading 15/22 600, title 30/36. Buttons 32 high: Keep/Reset 84, Reset settings and Replay the hello 150, Import backup 128. Pill notice h 30. Colours: settings-redesign palette; disabled ink 0.30 tier, reason 0.62 tier.

## Implement slices, in order
1. **Split** (`routes.rs` ROUTES/PAGES/spec, `glyphs.rs` Prompt glyph and its draw, `view.rs` 584 → 600 and tests, `window_tests.rs`). Smallest, no behaviour change.
2. **Dependent rows** (`routes.rs` captions, `settings_window.rs` enable pass beside the existing `CLICK_KEY`/`NWAIT`/`NGRACE` lines, caption swap, focus hand-off, `draw.rs` disabled switch).
3. **Reset confirm and import line** (`sohrus.rs` ids and `visible()`, `place.rs` shared line, `keyboard.rs` Esc, `settings_window.rs` RESET arm, `host/preferences.rs` BackupView caption).
4. **First run** (remove the guide from Settings and host, greeting line 3 and replay, `GUIDE_SHOW` to About). Update `first-run-greeting.md` and `settings-redesign.md` (route table, Get started) in the same commit.

## Risks
- 12 rows push the rail threshold to 600: windows 584–599 DIP high now get the compact picker. At 125% on a 768 p screen Settings was already compact.
- Muscle memory: Water and Agents move to their own rail rows. Search still finds every row by name.
- New users lose the Displays step; multi-monitor users rely on the every-monitor default and the right-click menu.
- Greeting line 3 needs the Shelf drop event to reach the greeting; if the Shelf tab is off it must skip, not stall.
- Reset confirm in place: Esc order in `keyboard.rs` must check the confirm before IDCANCEL, or Esc closes Settings mid-confirm.
- Greying `PPAUSE` when the Media tab is off means it can no longer be preset; its value is kept.
