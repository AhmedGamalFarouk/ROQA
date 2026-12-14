# Idle page: name it "Now" and add the next reminder

Status: spec, recommendations auto-accepted by the Chief while the owner slept (2026-12-14). Designer: Opus 5.5 worker.
Source: `reports/modules/06-navigation-today.md`, first slice (proposals 1 and 2). This reverses lumabar-redesign option A ("title stays Media", 2026-11-24) for the idle state only.
Owner decisions kept: Today tiles open nothing, no keyboard navigation, Today's default unchanged, no glance chevron (proposal 3 is not in this slice).
Mocks: `cook/design/idle-page/` (edited r952 stills, 96 dpi, 1 px = 1 DIP). `board.png` has before and after for Classic, Light, Liquid glass; one file per state and theme; `glyphs.png` compares the rail glyphs.

## Decisions

| What | Choice | Why |
|---|---|---|
| Idle header word | **Now** | The page is the clock plus the next thing: it is "now". One word, sentence case, no clash with "Today" (its own tab) or "Home" (reads as a separate place). |
| Idle rail glyph | **`Glyph::Clock`** (existing path: circle r10 on the 24 path grid, hands 12,6 → 12,12 → 16,14) | The page's hero is the clock. Already in the set, drawn by the same stroke rule (1.75 at 20, so 1.2 at the 14 rest size, 1.4 at 16 open). Reads apart from Timer at 14: Timer is a smaller circle with a crown and one hand (`glyphs.png`). No new path, 0 bytes of glyph data. |
| Rail hover label | **Now** | Same word as the header, so rail and header always agree. Fits the fixed 86 open cell (`rail_width`). |
| Playing | **Media** and `Glyph::Music`, unchanged | The player page draws no header; the rail note stays. |
| Settings | **Media**, unchanged | `Tab::name()` and the `tabmedia` store key stay, so Settings, backups and `normalize_order` do not change. |
| Next-thing line | **Reminder at 11:30** | Time only; the reminder's own words never show (shared screens). "Reminder" is the kind, not its text. Clock time from `prayer_os::time_label` (the Timer page's reminder rows use the same, so the two always match). Tabular numerals as every clock. 3 words. |

## States (all themes: Classic, Light, Liquid glass; only surface and ink change)

| State | Header | Rail Media slot | Line under the eyes | Mock |
|---|---|---|---|---|
| Idle, rest | Now | Clock, selected ink (Lamp in Classic and Liquid glass, dark ink in Light, as the note today) | first of: timer, reminder, prayer, weather, "Nothing playing." | `*-idle-rest.png` |
| Idle, reminder within 60 min, no timer | Now | Clock | Reminder at 11:30 | `*-idle-reminder.png` |
| Idle, rail hover on its slot | Now | open capsule: clock 16 + "Now", selected ink, Lamp dash under it (Light `#9A5200`) | unchanged | `*-idle-rail-hover.png` |
| Idle, rail hover on another slot | Now | Clock at rest | unchanged | (same as r952 `13-rail-hover`) |
| Playing or paused with the player shown | (player, no header) | Music note | (player) | unchanged, no mock |
| Media tab off | not shown | not in the rail | not shown | unchanged |

Line order, top wins: running timer ("Timer, 12 min left"), then **reminder due within 60 min** (only while the Timer tab is on, because a click opens Timer, where reminders live), then prayer, then weather, then "Nothing playing.". A reminder 61 min or more away is skipped. Click on the reminder line opens Timer.

## Media starts and stops

- One rule: name and glyph follow `scene.track.is_some()`, the same flag that picks the player layout. Header (`media.rs`) and rail (`tab_art.rs::rail`, which already computes `media` from it) read it in the same frame, so they never disagree.
- A song starts with the notch open: the page swaps to the player as today and the rail glyph swaps to the note in that frame. No new animation, no cross-fade (the page swap is the change the eye follows). The user's page pick during an open is untouched (`tabs::pick`).
- A song stops: the idle page returns with "Now" and the clock in the same frame.
- Collapsed pill: nothing changes; it has no header or rail.
- A rail hover open on the Media slot when the state flips: the label text changes in place; the 86 cell width does not, so nothing moves.

## Spacing (from `cook/design/spacing-system.md` and `notch-spacing.md`; nothing moves)

| Part | DIPs (from the body's top-left) | Source |
|---|---|---|
| Header "Now" | box 10 to 28, centre line 19, x 16; title 13 semibold, primary ink | `layout::page_title`, `LABEL` |
| Next-thing line | caption 10.5, trailing at 344 (`NOTCH_EXPANDED.width - PAD`), centre on `LINE` 101; hover wash capsule 24 high, 8 each side, capped at 128 wide | `media.rs` `LINE`, `layout::glance_at` |
| Rail rest | glyph 14 in a 16 slot, gaps 10, pad 8 x 4 | `rail_width`, `RAIL_GAP`, `RAIL_PAD_X/Y` |
| Rail open cell | 86 x 24, glyph 16 at +8, name from +28 to -6, Lamp dash 14 x 3, 1.5 above the rail bottom | `tab_art::items`, `RAIL_HEIGHT` |

"Reminder at 11:30" measures about 82 wide at caption size; "Reminder at 12:30 PM" style locales stay under the 112 text box (`right - 112`) because `time_label` drops the AM/PM marker.

## Code map (match on the symbol; lines drift)

| Change | File / symbol | Size |
|---|---|---|
| Idle word constant | `src/tabs.rs`: add `pub const IDLE_NAME: &str = "Now";` beside `Tab::name` (doc: the Media slot's name while nothing plays; Settings keeps `name()`) | +2 lines |
| Header | `src/graphics/media.rs::media_page`, the `"Media"` literal in the shared-header `draw_text` → `crate::tabs::IDLE_NAME` (this branch only runs with no track) | 1 line |
| Rail glyph and name | `src/graphics/tab_art.rs::items`: where it calls `Glyph::tab(tab)` (twice) and `tab.name()`, use the idle pair when `tab == Tab::Media && scene.track.is_none()`. One local `let (glyph, name) = ...` per item, no new type | ~4 lines |
| Glance source | `src/tabs.rs::glance`: new argument `reminder: Option<(u64, String)>` = (seconds until due, clock label). After the timer branch: `if tabs.on(Tab::Timer) && let Some((left, time)) = reminder.filter(|(left, _)| *left <= 3600) { return Some((format!("Reminder at {time}"), Tab::Timer)); }` | ~6 lines |
| Glance caller | `src/host.rs` the `crate::tabs::glance(...)` call (~L1011): build the pair from `pages.reminders.wait_secs(timer::wall_now())` and `prayer_os::time_label` exactly as `reminder_rows` does (local day seconds + wait). Only when the call already runs (idle Media drawn), so no new work otherwise. `host.rs` grows about 4 lines: check its ceiling; if it would pass, put a `Pages::next_reminder()` beside `reminder_rows` and keep the call one line | ~4 lines |
| Click | `src/host/notch_clicks.rs` glance click (~L684-700) already opens the returned `Tab`; nothing to change if it reads `glance`'s tab. Confirm it calls `glance` with the same arguments (it must pass the reminder too, or the click and the text disagree) | 0 to 2 lines |
| Tests | `the_glance_says_the_next_thing_from_a_tab_that_is_on`: add timer > reminder > prayer > weather, a reminder at 3600 s shows, 3601 s is skipped, Timer tab off skips it, and the text holds no label. Rail/header: a test that `IDLE_NAME != Tab::Widgets.name()` is not needed (constants) | ~15 lines |

Perf: no thread, timer or poll. `wait_secs` reads the first entry of a sorted list. The line refreshes whenever the idle page repaints (the per-minute clock repaint already redraws it), so a reminder enters the line within a minute of crossing the 60 min mark and leaves when `take_due` removes it. Implementer: confirm the open idle page repaints on the minute; if it does not, the line can be up to the next repaint late, which is acceptable (no new deadline).

Docs in the same commit: `README.md` if it names the idle page "Media"; `cook/design/lumabar-redesign.md` gets one line pointing here (title now "Now" when idle).

## Done when

1. Nothing playing: header "Now", rail Media slot shows the clock at rest and "Now" when hovered; a live track shows the player and the note.
2. `glance` returns "Reminder at <time>" for a reminder due within 60 min, after a running timer and before prayer; tests above pass.
3. Settings still lists "Media"; `tabmedia` unchanged.
4. `scripts\verify.ps1` passes; report the exe byte delta (expect under +300 B).
5. Second-monitor capture of `10-media-rest` and `13-rail-hover` (plus `34-{classic,light,liquid-glass}-media`), compared with the mocks here.

## Mock limits

Edited r952 stills, not renders. The hover rail is redrawn by script from the rest rail's colours: its drop shadow is missing and the Light ears show a faint light seam; the build draws it with the real `rail` code. The line text is drawn with Segoe UI Variable at caption size, so kerning may differ by a pixel. No mock of the player (unchanged; no playing still in r952).
