# Widgets redesign: living glyphs and card popups (design spec, 2026-12-01)

Designer: Sonnet 5.5. Authority: AGENTS.md, cook/brand/BRAND.md. Builds on `widgets-command-center.md` (six fixed dock widgets, cap 1 to 6, notch slots gone). Does not change which widgets exist, Settings, or the store.
Stills (2x, headless Chrome, sample data, not seen live): `widgets-sonnet/dock.png`, `pops.png`, `motion.png`. Source `widgets-sonnet/mock.html#dock|pops|motion`.

## Idea
Today a widget is a fixed glyph plus a long text, and its popup is a plain list of rows. The redesign moves the state into the glyph (it fills, follows the weather, holds the date) so the text shrinks, and turns each popup into one small calm card with a hero reading and a single line of voice. The tiles stay still at rest and move only when a value changes or the pointer arrives. Companion feel comes from three things: glyphs that react (one pop), a line that talks (7 words or fewer), and the eyes' existing moods (no new mood needed).

## Dock tiles (all six)
Tile frame is unchanged: 36 high capsule, glyph 20 at left pad 9, reading 13/500 tabular, hover chip Lamp 18%. Hover/press are the only new motion on a tile at rest-to-touch.
| Tile | Glyph now | Glyph new | Text now | Text new |
|---|---|---|---|---|
| Weather | PartlyCloudy always | By `Report.code`: Clear, PartlyCloudy, Cloud, Fog, Drizzle, Rain, Snow, Storm (all exist in `Glyph`); Clear after local sunset draws the moon | `29°` | `29°` (unchanged) |
| Prayer | Prayer | Prayer; stroke turns Lamp when the next prayer is under 15 min (prayer sun) | `Asr 12m` | unchanged |
| Calendar | Widgets (four squares) | Calendar leaf with the day number drawn inside (8.5/600 tabular, ink) | `Tue 24` | `Tue` |
| Water | Drizzle (a rain cloud) | New `Glass`: outline glass, inner fill rises with `drank / goal`, fill colour Lamp (progress fill), 0 glasses = empty outline | `3 of 8` | `3/8` |
| System | Drive | New `Pulse` (heartbeat line, 20 grid, stroke 1.75) | none | none |
| Timer | Timer | Ring: 14 DIP circle, track at 25% ink, Lamp round-capped arc = elapsed share; paused = ring and text at 0.60 ink, arc static | `18:04` | `18:04` |
- Drawing: Glass and Pulse and the ring go in `graphics/glyphs.rs` like the other glyphs. The Calendar date is text drawn over the leaf in the same pass as the reading. No new fonts.
- The Water fill and Timer arc are progress fills, the Prayer sun is the prayer sun, so the accent rule holds (BRAND section 3). Calendar never uses Lamp on the tile.
- Unknown weather code or no report yet: Cloud glyph at 0.60 ink, text `--`. No spinner, no shimmer.
- Width: Calendar drops about 18 DIP, Water about 10; `dock::fit_widgets` widths come from the new strings, no other layout change.

## Tile motion (event-driven, three curves only)
| Moment | Motion | Curve and time |
|---|---|---|
| Pointer enters tile | chip fades in (existing hover); glyph scales 1.0 to 1.10 | pop 360 ms (overshoot 6%) |
| Pointer leaves | chip and glyph settle back | settle 220 ms (existing `HOVER_OUT_TIME`) |
| Press | glyph 0.92, then back on release | pop 360 ms |
| Reading changes (the minute turns, Add a glass, weather refresh) | old text slides up 4 px and fades, new text slides in from 4 px below | slide 240 ms; skipped if the new text is the same |
| Water add (tile or popup) | glass hops up 3 px with scale 1.08, fill rises, then rests | hop pop 360 ms, fill settle 260 ms |
| Water goal reached | the hop plays once, fill full; eyes get the existing `Happy` mood peek | pop 360 ms; no confetti |
| Timer chip appears | tile grows from 0 width to full, ring fades in | pop 360 ms |
| Timer chip leaves | shrinks to 0 width, fades | settle 260 ms |
| Prayer under 15 min | stroke cross-fades ink to Lamp once, at the minute the threshold is crossed | settle 260 ms |
Nothing loops. Reduced motion or `--fast`: times x0.6, overshoot clamped to 1.0, text and glyph changes become a 120 ms cross-fade.

## Popups
One shared card: width 300 (Calendar 308), pad 10, radius 28, tiles inside radius 20 (28 minus inset 8), buttons capsules (radius = height/2). Header row: glyph 20, title 15/600, optional right caption 12/400 at 0.70 ink. Body rows 36 high. Open: card scales 0.96 to 1.0 from the tile centre while rows fade in, pop 360 ms; close: settle 180 ms (existing linger rules). Hover popups keep the existing owned placement, 14 DIP gap, dismissal and rows-update-in-place rule (`update_rows`).
| Widget | Layout | Copy (7 words or fewer) |
|---|---|---|
| Weather | Header: glyph by code, place name, condition at right. Hero `29°` 28/600. One line of voice. Three to four hour tiles (68 high): time 10.5/500, glyph by hour `code`, temp 12/600; the first is "Now" in the n3 raised fill | Line by rule, first match: code Rain/Drizzle/Storm `Rain soon. Take an umbrella.`; temp 35 or over `Hot out. Drink some water.`; temp 10 or under `Cold out. Wear a layer.`; else no line. No report: `No weather yet. Trying again soon.` |
| Prayer | Header `Asr in 12 min`. Day line: 6 DIP capsule track, five 8 DIP dots at the prayer times, passed ones n6, future ones n6 at 30%, a 12 DIP Lamp sun at the current position. Five 36 high rows: passed at 50% ink, next one in an n3 capsule with the Lamp dot, rest plain | Header only. Within 1 min: `Asr is now.` |
| Calendar | Header: month and year centred, 28 capsule arrows (replace the "Previous month" and "Next month" rows). Weekday letters 10.5/500 at 0.70, 32 DIP cells, today = Lamp capsule with `#14161A` ink (Light: white). Click the title returns to today | none |
| Water | Header `Water`, caption `3 of 8`. One 22 x 34 capsule pip per glass (cap 12 pips; above that a 6 DIP capsule bar), filled Lamp bottom-up; the next unfilled pip is the target. Full width primary capsule `Add a glass` (the one Lamp fill), a 36 round `minus` beside it, shown only when drank > 0 | Goal reached: caption `Goal reached.` and the button reads `One more` |
| Timer | Header `Timer`, caption the mode (`Focus`, a label, or blank). 96 DIP ring with the time at 22/600 in the middle, Lamp round-capped arc. Buttons: running `Pause` (primary Lamp) and `Add 5 min` (n3); paused `Resume` (primary) and `Cancel` (n3) | existing |
| System | Header `System`, caption by CPU: under 30 `All calm`, 30 to 79 `Busy`, 80 or more `Working hard`. Four rows: label 12 at 0.70, capsule meter 6 DIP (Lamp fill) for Processor, Memory, Disk, value at right 12/500 tabular. Network has no meter, only the speeds | `Measuring` while the first sample is pending |
Errors and empty states use n9 ink on the n3 tile with the existing `Not available` line, never red.

## Themes
Surface and ink only; Lamp becomes `#9A5200` and ink on Lamp becomes white in Light. Frosted tint and Liquid glass use their baked card surface (no live blur). The tile hover chip, track (18% ink, Light 30%) and n3 raised fill come from the existing palette.

## Performance
- Zero idle work added. All values still come from the minute clock, weather fetch policy, water and timer events. System still samples at 1 s only while its popup is open (`refresh_stats`).
- Tile animations run on the one motion clock only while a hover, press, change or appear/leave is in progress; frames stop at rest. A hidden or tucked dock does nothing.
- Glyph draws are static paths (a Glass fill and a Timer arc are one path each). The ring arc re-draws only when the timer text changes (each second only while the chip is on screen, the existing `dock_timer_ticks` rule).
- No new thread, timer, font file, or dependency. Weather hour glyphs read `Hour.code`, already fetched.
- Exe size change expected: small (three glyphs, popup layout). Report the byte delta.

## States
| State | Result |
|---|---|
| Widget limit hides a tile | unchanged: hidden, no popup |
| Weather not loaded | Cloud 0.60 ink, `--`; popup `No weather yet. Trying again soon.` |
| Prayer not configured or no rows | popup `Not available` (existing) |
| Water goal 0 or over 12 | bar in place of pips; goal 0 hides the fill |
| Timer paused | ring and text 0.60 ink; Resume primary |
| Timer finished | chip leaves; the notch alert owns it (unchanged) |
| Narrow dock | `fit_widgets` drops tiles from the right as today |
| Right-to-left dock | glyph and text order mirror as today |

## Build first (each step passes verify.ps1)
1. Glyphs: `Glass`, `Pulse`, Calendar leaf with the date, Timer ring (`graphics/glyphs.rs`), and the Weather glyph by code in `draw_button`. Text changes (`Tue`, `3/8`) in `refresh_widget_readings`. Biggest look change, smallest code.
2. Tile hover and press pop and the value roll (reuse the dock's hover float; add one eased scale).
3. Popup cards: add item kinds `Hero`, `HourTiles`, `Pips` and `Ring` beside the existing `Limit`, `Pair` and `CalendarWeek` in `dock_menu.rs`, then move Water and Timer first, then Weather, Calendar, Prayer day line, System.
4. Voice lines and System caption rules (pure functions with unit tests).
5. Timer chip grow and leave, Water goal peek.
6. Second-monitor live pass: five themes, narrow dock, RTL, reduced motion.
Tests: voice line by weather code and temp, System caption thresholds, pip and bar choice by goal, widths from the new strings in `dock.rs`.

## Not doing
Live CPU on the tile, sparklines, per-widget settings, new widget kinds, tooltips, ring or glow animation at rest, extra accent colours, drag ordering.
## Open for the owner
1. Calendar tile shows `Tue` beside the date glyph. Keep, or show only the glyph?
2. System tile stays glyph only (no live number). Confirm.
