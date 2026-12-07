# Council M2 (Opus 5.5): Notch UX, layout and flows

Scope: `src/host/notch_clicks.rs`, `src/host/notices.rs`, `src/tabs.rs`, `src/eyes.rs`, notch drawing in `src/graphics/tab_art.rs`,
`src/layout.rs`, `src/layout/notice_footer.rs`, against `cook/design/{notifications,lumabar-redesign,live-pills}.md`, BRAND, RUBRIC
and AGENTS.md hard rules. Evidence: code read by span; stills `cook/stills/r21/{01,10,11,13,32}-*.png` (HEAD 4165db4, two days
behind 435d3f2) and `cook/design/notice-redesign/*.png`. No live run.

## Score: 7.2 / 10

Strong: one capsule grammar, one Lamp action per page (Pause, Snooze), glyph rail readable at rest, tab choice remembered with
the live Media tab winning (`tabs::pick`), glance line that routes to the tab it speaks for, guarded clicks (settle guard, press
and release on the same chip, stale footer identity), compact bell/reminder row that leaves the panel closed.
Weak: small feedback pills still bloom the whole panel, the rail moves under the pointer, three header grammars, a crowded Timer
start page, and notice copy off the voice rule.

## Findings, most severe first

1. **A Caps Lock or language pill opens the whole notch, on every monitor.** `key_pill` (`notices.rs:362`), `toggle_mic`
   (`:400`), `rain_soon` (`:383`) go through `pill_with` -> `present_notice` -> `open_notches` (`notices.rs:416`,
   `host/dock_widgets.rs:6`), which sets every visible notch's motion target to 1.0: page, rail and the row under it, for a
   2 s "Caps Lock on". `show_device` and `show_headphones` (`notices.rs:123-164`) do the same for "Speaker connected." Only
   `Extra::Bell | Snooze | Snoozed` (`power.rs:133`) get the compact row the owner asked for ("should not open up the whole,
   maximized notch"). Highest-frequency notices, most disruptive presentation (Nielsen: user control; aesthetic and minimal).
   *Fix:* see spec R1.
2. **The rail moves under the pointer.** `rail_width` grows a hovered glyph from 16 to 86 DIP and `rail_size`/`rail_bounds`
   re-centre the rail (`layout.rs:1102-1160`); still `13-rail-hover.png`: rail 205 -> 275 px, the active Media capsule jumps
   35 px left. Every sibling target shifts while the pointer travels; `rail_tab_at` hits against the animated widths, so a
   sweep toward a tab lands on its neighbour mid-tween (Fitts; consistency). *Fix:* spec R2.
3. **Three header grammars on one panel.** The title slot shows the tab name (Media, Prayer, Timer, Today), the city on
   Weather, a timer label when set, and a Files/Copied switch on Shelf (`tab_art.rs:407-424`). The tab name repeats the active
   rail capsule 100 px below it. Owner locked "title stays Media" (2026-11-24), so this is an owner question, not a fix:
   title = context only (city, timer label, Hijri date for Prayer), never the tab name.
4. **Timer start page mixes a question with other flows.** "How long?" heads 4 presets, then a second row of different-width
   chips (Focus, Remind, Stopwatch) and a two-line 10.5 px hint squeezed right (`tab_art.rs:559-597`; `10-widgets-rest.png`,
   which is actually the Timer page). Remind opens a separate window and Stopwatch counts up: neither answers "How long?".
   *Fix:* spec R3 (optional).
5. **Notice copy off the voice rule.** `notch_clicks.rs:403-404` "Allowed" / "Denied" have no period (BRAND 8: every notice ends
   with a period except a live readout). *Fix:* "Allowed." / "Denied.".
6. **A bell row click dismisses, users expect the app.** "Mail: Your receipt is ready" vanishes on click (`notch_clicks.rs:211-228`);
   only a ROQA download line opens something (`open_saved`). Mismatch with the real world (Nielsen 2). Owner question: open the
   source app when `toast.rs` knows its AUMID, else dismiss. Not in the spec (bigger than a one-implementer change).
7. **Mic dot beats click-to-open on the closed pill.** `click_control` checks the mic dot first (`notch_clicks.rs:316-327`), so a
   click aimed at opening the pill near the dot mutes the mic. Low; keep, but consider only taking the dot when the panel is open.
8. **Weather footer "Open-Meteo" sits about 14 px right of the "Clear" column** (`10-weather-rest.png`). Nit; align to `layout::PAD`.
9. **Collapsed running timer splits one fact across the pill:** a dim ring left, "5m" far right (`11-timer-collapsed.png`). At
   0.35 opacity the ring reads as a hollow dot, not a timer. Nit; put the minutes inside or beside the ring.

## Rearrangement spec (one Sonnet implementer, two commits)

Read AGENTS.md and `.agents/skills/rust-best-practices`. No new timer, thread, window, option or setting. Run `scripts\verify.ps1`,
report the exe byte delta.

**R1. Peek kind for short notices (compact, never opens the panel).**
- `src/power.rs`: add `Extra::Peek` ("a short plain line in the compact row"). `footer()` and `plain()` include it.
- `src/host/notices.rs`: `pill` uses `Extra::Peek` (covers `key_pill`, `toggle_mic`, `rain_soon`); `show_device` (non-drive
  lines only, the drive with Eject keeps today's path) and `show_headphones` announce with `Extra::Peek` and call
  `present_notice()` instead of `open_notches()`.
- Compact and footer row draw (`src/layout/notice_footer.rs`, its painter in `src/graphics*.rs`): Peek has no icon slot; text
  starts where the icon would (x=20 compact, same inset open) and centres vertically. Click on the row dismisses after the settle
  guard, exactly as Bell does minus `open_saved` (`open_saved` is already guarded by `extra == Bell` at
  `notch_clicks.rs:218`; add `Peek` to the lists at `:54`, `:186`, `:194` and the hover refresh at `:246`). Hover holds as for Bell.
- Unchanged: prayer, timer done, Ask, Eject, Progress, and plain `show_notice` errors keep opening the panel.
- Grep every `match` on `power::Extra` and every `Extra::Bell` for exhaustiveness. Tests in `power.rs`: Peek is plain (queues,
  dismissible) and `footer()`.
- Done when: with the notch closed, Caps Lock shows the compact row only (motion target stays below 1.0); with it open, the
  footer shows under the current page without a tab switch.

**R2. Stable rail: hover never changes geometry.**
- `src/layout.rs` `rail_width`/`rail_height`: widths come from the active tab only (active 86, others 16); hover expansion no
  longer feeds layout, so `rail_bounds`, `rail_item`, `rail_slot`, `rail_tab_at` stay fixed while hovering.
- Rail painter (`tab_art.rs` near `:185-205`): a hovered inactive glyph draws at ink 1.0 on a 22 DIP n3 capsule (theme tile
  colour), driven by the same `rail_fx.expansion` tween as alpha (pop). No label on hover; the name appears once selected.
- Update the layout tests that assert hover widths. Done when: hovering any glyph moves no other glyph by a pixel.
- Owner-visible change: hover no longer shows a tab's name (lumabar spec said it does). Flag it in the report.

**R3 (optional, second commit). Timer start page on one grid.** Row 2 uses `page_button(i, 1)` cells 0-2 for Focus, Remind,
Stopwatch (same width as the presets); cell 3 shows one 10.5 px line "25 min, then 5." at ink .6. Delete the two-line hint and
`focus_hint`; move `remind_button_at`/`watch_button_at` to the same cells. Copy fix 5 rides in this commit.

## Out of module
- `cook/tools/capture-lib.ps1:109-115` `Select-Tab` clicks dot-rail pixel positions (17 px pitch) and still lists `limits`; with the
  glyph rail the "widgets" still is the Timer page and the Today page has never been captured. The r21 fixture also shows only
  five glyphs, so Today may be off in the capture store. Fix the tool to click by order, not pixels (tool owner, not a new script).
- `cook/design/lumabar-redesign.md` describes hover labels; update it if R2 lands.
