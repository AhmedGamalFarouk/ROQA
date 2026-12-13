# Open notch: one spacing system

Status: spec for owner review. Designer: Opus 5.5 worker, 2026-12-13.
Inputs: `cook/stills/r940` (newest notch stills, 96 dpi, so 1 px = 1 DIP), the notice mocks in `cook/design/notice-redesign`, Nusa refs `cook/refs/R01-R21`.
Stills: `cook/design/notch-spacing/` (`system.png`, one before/after sheet per tab, `overview-after.png`).
All numbers are DIPs from the open body's top-left corner (panel 360 x 128, bottom radius 40). "Ink" means where the visible glyphs are, not the text box.

## Why it feels off (the short answer)

The header is the only part every page shares. Under it, every page picks its own top, its own bottom and its own chip size:

- The first content line starts anywhere from 28 to 42, so switching tabs makes everything under the title jump.
- The last content line ends anywhere from 86 to 120. Prayer and Dhikr chips sit on the rounded bottom corner with 0 clearance. Timer (running) and Shelf leave 34 to 42 empty at the bottom.
- Chips come in 22, 24 and 28 heights, with 6 or 8 gaps, sometimes on the same page.
- Three pages leave the 16 side margin (Media clock at 64, Weather source at 30, the notice plate at 24).

Nusa's pages (R02 to R06) feel finished for one reason: every page ends its content at the same line (117 to 121 of 140) and starts it right under the same header. ROQA already has the right constants (`PAD 16`, `BODY_Y 38`, `GUTTER 8`, `CHIP_H 24`, `TILE_RADIUS 14` in `src/layout.rs`), but the pages don't use them. They use hard-coded numbers such as 28, 30, 34, 36, 60, 80 and 92 instead.

## Measured problems (before values)

Global (all pages):

| # | Problem | Measured before |
|---|---|---|
| G1 | No shared content top | first content box: Prayer 28, Dhikr 30, Timer value 34, Weather tile 36, Shelf zone 37, Today and Timer label 38, Media clock ink 42. The header box ends at 28, so the gap under it ranges from 0 to 14 |
| G2 | No shared content bottom | last content ends at: Prayer and Dhikr chips 120 (0 clearance to the corner curve at x 16), Today 114, Weather and Timer mode row 113 to 116, Media 104, Shelf 94, Timer running 86. Bottom margin ranges from 8 to 42 |
| G3 | Chip sizes vary | presets 24 high with 8 gaps, mode chips 22 high with 6 gaps, Prayer and Dhikr chips 28 high with 6 gaps |
| G4 | Left edge broken | Media clock ink at 64, date at 33, Weather source at 30 (`PAD + TILE_RADIUS`), Media status line ends 46 from the right |
| G5 | Notice plate off the margin | plate inset 24 (`notice_footer::INSET`), while every page uses 16 |

Per tab (the numbers match the red markers in each sheet):

| Tab | # | Problem | Before |
|---|---|---|---|
| Media (nothing playing) | 1 | Clock centred in a left zone, not on the margin | ink x 64 to 167, y 42 to 68 |
| | 2 | Date and Hijri date centred under it, on two more left edges | date x 33, Hijri x 77 |
| | 3 | Status line "Fajr at 5:07" floats right | right inset 46 |
| | 4 | Dead strip under a centred group | 24 empty (104 to 128) |
| Weather | 1 | Hours tile starts 2 above the band and is 60 tall | tile y 36 to 96 |
| | 2 | "H 31° L 19°" floats between "Clear" and the tile, aligned to nothing | x 110 to 162 |
| | 3 | "Open-Meteo" on its own indent | x 30, y 103 to 116 |
| | 4 | Bottom crowded on the left, empty under the tile | 12 at left, 32 under tile |
| Prayer | 1 | Prayer name glued to the header | box y 28 (0 gap), ink 7 below the title's ink |
| | 2 | The spare room collects in the middle | 0 above, 20 between countdown (72) and chips (92), 8 below |
| | 3 | Chips sit on the rounded corner | chips y 92 to 120, corner edge at x 16 is y 120 |
| Timer (idle) | 1 | "How long?" crushed onto the preset chips | ink ends 57, chips start 60 (3 gap) |
| | 2 | Focus hint squeezed into two lines beside the mode chips | 106 x 26 box at y 90, 10.5 text |
| | 3 | Two chip systems on one page | 24 high with 8 gaps above, 22 high with 6 gaps below |
| Timer (running) | 1 | Group hugs the top, big empty bottom | content 40 to 86, 42 empty |
| | 2 | Progress bar closer to the value than to the panel's rhythm | bar y 80 to 86, 16 under the value |
| Shelf | 1 | Drop zone too short, dead bottom | zone y 37 to 94 (56 tall), 34 empty |
| | 2 | Zone starts on its own line | 37 (others 36 to 40) |
| Today | 1 | Tiles 2 off the band | y 38 to 114 (76 tall) |
| | 2 | Tile corner close to the panel corner | 6 clearance at the margin. This is the closest page to the system |
| Dhikr | 1 | Count track runs through "Tap to count" | text box 62 to 76, track 74 to 77 (overlap) |
| | 2 | Chips on the rounded corner | 92 to 120, same as Prayer 3 |
| | 3 | Count group and bead share no line | "0" ink 41, "of 33" 72 to 86; bead 36 to 88 |
| Notice row | 1 | Plate not on the page margin | inset 24 vs 16 |

Header and rail: no spacing defects. Every header item centres on line 19 (title box 10 to 28, action slots 7 to 31, Shelf switch 8 to 30). The rail handle hangs from 128 to 142 as the brand intends.

## The system

See `notch-spacing/system.png`.

| Token | Value | Rule |
|---|---|---|
| Base unit | 4 | Every offset is a multiple of 4; rhythm steps are 8 |
| Panel | 360 x 128, radius 40 | unchanged |
| Side inset | 16 | everything: pages, footers, notice plate. Nothing starts at 12, 24 or 30 |
| Header | box 10 to 28, centre line 19 | unchanged: title left, one action right at inset 16 |
| Header to content | 12 | content band starts at **40** |
| Content band | **40 to 112** (72 = 3 x 24) | nothing below 112, so the bottom inset is 16 and the content clears the 40 corner by 8 at the margin |
| Hero row | 40 to 80 | the page's value (time, temperature, prayer name, count) |
| Action row | 88 to 112 | one-line chips 24 high; two-line chips (Prayer, Dhikr) 28 high at 84 to 112 |
| Tile block | 40 to 112 | a full-band tile is 72 tall, radius 14 (Today tiles, Weather hours, Shelf zone) |
| Gaps | 8 | between chips, tiles and rows (6 goes away) |
| Short pages | centre the group in the band | a page with less than a full band (Timer running, Timer idle, Media idle) shares the empty space equally above and below, instead of leaving it all at the bottom |
| Value + unit | unit beside the value, on its baseline, 8 apart | "4:59 left", "0 of 33" |
| Footer line | last line of the band | x 16, bottom at 112 (Weather source) |
| Rail | unchanged | handle 128 to 144 below the body |
| Notice plate | x 16, width 328, top = 120 | 8 under the band, same inset as the page |

## Per tab, before and after

Each sheet has the r940 still on the left with numbered problems, and the proposed layout on the right. Dashed lines mark the 16 margins and the 40 to 112 band. The mocks are made by moving pieces of the real stills (no redrawing), so type and colour are exactly what ships today.

| Tab | Sheet | After |
|---|---|---|
| Media, nothing playing | `notch-spacing/media.png` | clock, date and Hijri date left on the margin (ink 44, 80, 96), mascot and status right-aligned to 344, with the status sharing the Hijri date's baseline |
| Weather | `notch-spacing/weather.png` | icon and temperature at 40; hours tile 40 to 112 (72 tall, hours centred in it); "Clear" and "H 31° L 19°" on one baseline at 84, H/L ending 12 before the tile; "Open-Meteo" at x 16, ending at 112 |
| Prayer | `notch-spacing/prayer.png` | name and countdown 40 to 76, arc moved down 6, chips 84 to 112 |
| Timer, idle | `notch-spacing/timer.png` | "How long?" removed (the chips ask it); presets 48 to 72, mode row 80 to 104, centred in the band; the Focus hint moves to the header's right cue: "25 min work, 5 min rest." |
| Timer, running | `notch-spacing/timer-running.png` | value and Pause/Cancel row 52 to 76, bar at 96, group centred in the band |
| Shelf | `notch-spacing/shelf.png` | drop zone 40 to 112 (72), icon and copy centred in it |
| Today | `notch-spacing/today.png` | tiles 40 to 112 (72 tall instead of 76) |
| Dhikr | `notch-spacing/dhikr.png` | "0 of 33" as value + unit at 44; bead capsule 40 to 76 (36 tall, radius 18) with the name and the track inside it and "Tap to count" removed; chips 84 to 112 |
| Notice row | `notch-spacing/notice.png` | plate x 16 to 344 instead of 24 to 336 (the page above is the older Media mock, unchanged) |

All proposed pages side by side: `notch-spacing/overview-after.png`.

Mock limits: the Today tiles are squashed 5% to show 72 tall (the build reflows them). The mocks keep today's 6 gaps between Prayer and Dhikr chips and the 22 mode chips, so the 8 gap and 24 height are not visible yet. The Media sheet shows the open state only.

## Code map

Line numbers are from today's checkout; match on the symbol name, not the number. `src/layout.rs` holds the grid; most page positions are literal numbers in `src/graphics/tab_art.rs` and `src/graphics/media.rs`, and moving them onto the grid constants is the change.

Grid (src/layout.rs, L53-59):
- `BODY_Y` 38 → **40**.
- Add `pub const BODY_END: f32 = 112.0;` beside it. Hero row and action row derive from it: `ACTION_Y = BODY_END - CHIP_H` (88) and two-line `BODY_END - 28` (84). Two new constants, no new abstraction.
- `GUTTER` 8 and `CHIP_H` 24 stay; pages must use them instead of literals.
- `BODY_Y` is also read in 4 places outside layout.rs (`grep BODY_Y src`). Each one moves down 2 with this change; check them in the stills.

| Tab | Where | Change |
|---|---|---|
| Media idle | `graphics/media.rs::media_page`: `row()` (L34ff, left 12), clock `row(15 + 36*open, 24)` L53, date `row(82 ..)` L98, Hijri `row(100 ..)` L103, the mascot and status zone (L132ff) | left 12 → `PAD`, the clock/date/Hijri leading-aligned on `PAD` at ink 44 / 80 / 96. To keep the pill-to-panel slide continuous, lerp the rect's left edge from the pill's centred box to `PAD` with `open` (no new clock). Status right-aligned at `width - PAD`, baseline with the Hijri date |
| Weather | `tab_art.rs::weather_page`: icon L1002, temp L1009, "Clear" L1015, H/L L1021, tile L1027 `(tile_x, 36, TILE_W, 60)`, hour rows L1047/1058/1065 (42/56/73), day rows L1092/1107 | tile → `(tile_x, BODY_Y, TILE_W, BODY_END - BODY_Y)`, hour and day rows +10 (centred in 72); "Clear" and H/L y 80 → 84, H/L right-aligned to `tile_x - 12` |
| Weather footer | `layout.rs::FOOTER` L492 `(PAD + TILE_RADIUS, 103, 286, 13)` | → `(PAD, BODY_END - 12, 286, 12)` |
| Prayer | `tab_art.rs::prayer_page` name L1155 `(PAD, 28, ..)`, countdown L1161 `(PAD, 54, ..)`; `sun_arc` L1812 (`66.0 - 22.0 * ..`); `layout.rs::prayer_chip` L468 | name 28 → 35, countdown 54 → 61, arc base 66 → 72; chip y 92 → `BODY_END - 28`, gap 6 → `GUTTER` (also `FAST_TICK` y 58 → 64 so Ramadan mode moves with the arc) |
| Timer idle | `tab_art.rs::timer_page` "How long?" L638; `layout.rs::page_button` L610 (presets y 60, gap 8); `MODE_ROW` 92 / `MODE_H` 22 L646-647; `focus_hint` L654; `header_cue` L658; literal 92 rows at tab_art L685/L706 | drop the "How long?" draw; presets y 60 → 48; `MODE_ROW` 92 → 80, `MODE_H` 22 → `CHIP_H`, mode gap 6 → 8; draw the Focus hint in `header_cue` instead of `focus_hint` (remove `focus_hint`); L685/L706 use `MODE_ROW`, not 92 |
| Timer running | `layout.rs::PAGE_VALUE` L720 `(PAD, 34, ..)`; `page_button` beside branch y 40 L616; `tab_art.rs::timer_bar` L762 `y = 80` | value 34 → 46, buttons 40 → 52, bar 80 → 96. `REMIND_TOP` (L922) and reminder rows are unchanged |
| Shelf | `layout.rs::shelf_zone` L737 `(PAD, BODY_Y, .., 56)`; `tab_art.rs::shelf_page` icon L814 (y 56), lines L821/L827 (48/70); `shelf_switch` and `shelf_action` unchanged | zone height 56 → `BODY_END - BODY_Y`; icon and two lines +12 (centred in 72). `SHELF_CELL_H` rows of a filled shelf start at `BODY_Y` |
| Today | `layout.rs::TODAY_TILES` L512, `TODAY_PLUS` L517; `tab_art.rs::today_page` inner offsets L549-606 | tile height 76 → `BODY_END - BODY_Y` (72); `TODAY_PLUS` y uses 72; water bar `wy + 58` → `wy + 56` and the date's lines −2 |
| Dhikr | `layout/dhikr.rs`: `BEAD` L5 `(136, 36, 208, 52)`, `chip()` L17-20 (y 92, gap 6); `tab_art.rs::dhikr_page` count L1534 `(PAD, 30, ..)`, "of 33" L1541 `(PAD, 72, ..)`, name L1554, "Tap to count" L1561, track L1566 | `BEAD` → `(136, BODY_Y, 208, 36)`; chip y → `BODY_END - 28`, gap → 8 (`WIDTH` uses `3 * 8`); count box 30 → 38 (ink 44); "of 33" beside the count, baseline-aligned, 8 after it; name at `BEAD.1 + 4`, track at `BEAD.1 + BEAD.3 - 10`; drop the "Tap to count" line. `hit_at` and the reading page (`CARD`, `PREV`, `NEXT`, `READ_HEIGHT`) are untouched |
| Notice row | `layout/notice_footer.rs::INSET` L6 | 24 → `super::PAD` (16); plate width follows |

Tests to update with the constants: the `days_tests` and `dhikr::tests` geometry checks, any test that pins `BODY_Y`, `prayer_chip` or `TODAY_TILES`, and the reading-page test (it should stay green unchanged). Add one test: every page's interactive bounds end at or above `BODY_END` and start at or after `PAD`.

Out of scope here: the media page while a track plays (`media_plan`, `MEDIA_CONTROLS`), lyrics and sysbar rooms, the reading page, Settings.

## Owner decisions (recommendation first)

**Owner answer (2026-12-13):** yes to all 8.

1. **Content band 40 to 112, bottom margin 16 on every page.** Recommended. It fixes the chips sitting on the corner (Prayer, Dhikr) and the dead bottoms (Shelf, Timer). The alternative is to keep each page's own bottom.
2. **Short pages centre their group in the band** (Timer running, Timer idle, Media idle). Recommended over top-anchoring, which keeps today's empty bottoms.
3. **Media idle: clock, date and Hijri date on the left margin** instead of centred in a left zone. Recommended: one left edge on every page. The open animation still slides continuously (the rect's edge is lerped). Alternative: keep them centred, but in a zone that starts at 16.
4. **Timer idle: remove "How long?"** and move the Focus hint into the header's right cue ("25 min work, 5 min rest."). Recommended: the chips ask the question, and the hint gets one readable line. Alternative: keep the label at 40 to 52 and the presets at 56, which keeps the rows tight.
5. **Dhikr: remove "Tap to count"** and show "0 of 33" as value + unit. Recommended: it fixes the overlap, and the capsule looks pressable. Alternative: keep the line and grow the bead to 44, which pushes the chips to 92 and back onto the corner.
6. **One chip grammar: 24 high (28 for two-line), 8 gaps.** Recommended. The Prayer chips narrow from 60.8 to 59.2 wide and the Dhikr chips from 77.5 to 76; the labels still fit.
7. **Notice plate on the 16 margin.** Recommended.
8. **Rail stays as the hanging handle.** Recommended (brand apply order 5). Nothing in it is mis-spaced.

Line ceiling: `src/layout.rs` is 2,773 lines, already over 2,500, so it has a no-growth ceiling. This change adds 1 line and removes `focus_hint` (about 4), so it should not need a raise.
