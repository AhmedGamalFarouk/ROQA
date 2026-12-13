# One spacing system for all of ROQA

Status: spec for owner review. Designer: Opus 5.5 worker, 2026-12-13.
Base: `cook/design/notch-spacing.md` (approved 2026-12-13, being built). This spec takes its grid (4 base unit, 16 side margin, chips 24/28 with 8 gaps, one bottom line) to every other ROQA surface. The tray right-click menu is out of scope (plain Windows menu, owner decision).
Inputs: `cook/stills/r932` (dock, menus, folder, preview), `r940/31-classic-dock`, `r941` (Settings), `cook/stills/command-center/main.png`, `cook/design/water-menu/built-*` (built widget card), `cook/design/sleek-notices` (notice pill spec mock). All 96 dpi, so 1 px = 1 DIP.
Stills: `cook/design/spacing-system/`. Each sheet has the real still on the left with numbered problems, and the proposed layout on the right, made by moving pieces of that still (type and colour are exactly what ships). Two surfaces have no capture and are drawn from the code's numbers: the reminder editor and the group strip.

## Why it feels uneven (the short answer)

The parts are already close: most sizes are on a 4 grid and most insets are 16. What breaks the rhythm are the few values 2 off the grid, and they sit exactly where the eye compares two surfaces:

- Text starts 18 in on every list popover but 16 on the notch and 16 in a Settings row.
- Gaps are 6 in some places (popover pad, Command Center, notice buttons, Settings label gap, compact header) and 8 or 10 in others.
- Settings rows are 42 or 52 high, so the toggle and picker column steps 42, 52, 41, 53 down a page.
- The right margin of Settings is 38 (24 plus the 14 scroll gutter), the left is 24. In compact Settings it is 30 against 16.
- The dock gives separators 9 to 17 of room on each side, never the same twice.

## Token table (one table, every surface)

All values in DIPs. Every offset and size is a multiple of 4; the only exceptions are hairlines (1 to 2) and a value centred inside a fixed box.

| Token | Value | Used by |
|---|---|---|
| Base unit | 4 | everything |
| `gap` | 8 | between chips, buttons, tiles, list rows' capsules and their panel edge (`pad`), a popover and the thing that opened it, header parts in compact Settings |
| `near` | 12 | glyph edge to a separator on the dock; Command Center section break; Settings rail inset (unchanged) |
| `edge` | 16 | where text and content start on a surface: open notch, list popovers (pad 8 + 8), notice pill, Settings rows, reminder editor, preview title |
| `roomy` | 24 | widget cards (all four sides, optically), Settings page margin (left and right) |
| `section` | 16 | between two Settings cards; under the notch band |
| Chip | 24 (two-line 28) | notch chips, notice buttons 28 |
| Control | 32 | Settings pickers, buttons, tabs, search; reminder field and buttons; preview close |
| List row | 36 | every list popover row, combo list rows (unchanged `edge::ROW_H`) |
| Tap row | 44 | dock buttons, Settings rail items, one-line Settings rows (42 to 44) |
| Two-line row | 56 | two-line Settings rows (52 to 56); dock app slot |
| Bar | 64 | dock and group strip |
| Radius | capsule = h/2; container = what it holds + its pad | list popover 26 (row 18 + pad 8), Command Center 32 (tile 24 + pad 8), card and open notch 40, Settings card 12 (a page section, not a capsule) |

Board: `spacing-system/system.png`.

## Per surface: measured before, problems, after

### Dock bar (`dock.png`)
Measured (r940 Classic, r932 floating): bar 64 high, radius 32, end pad 8, app icons 40 in 56 slots (16 between icons), buttons 44, all vertically centred on the bar's middle line. Start glyph 21 from the left end, show-desktop grip 14 from the right end (by design: it hugs the end).
| # | Problem | Before |
|---|---|---|
| 1-4 | Room beside each separator differs | glyph edge to hairline: 11 and 12, 14 and 9, 14 and 13, 13 and 17 (r932); 13/14, 16/11, 16/15, 15/19 (r940) |
| 5 | Tail set gap is off grid | `GROUP_DIPS` 10 |
| 6 | Two widget widths off grid | Calendar 66, Timer 86 |
After: 12 from glyph edge to hairline on both sides of every separator; group gap 8 (hairline centred in it); Calendar 68, Timer 88. The bar changes width by a few DIPs and re-centres.

### Group strip and group card (`group-strip.png`, `card.png`)
The strip is a mini dock: same bar 64, pad 8, widget widths, 8 above the dock (`dock_strip::GAP_DIPS`). It inherits every dock fix (Calendar 66 to 68). No capture; drawn from `dock.rs` widths. The group card is the widget card below.

### Widget cards: Weather, Prayer, Calendar, Water, System, group card (`card.png`)
Measured (water-menu built capture): width 304, radius 40, content inset 26, title box 18 from the top (ink 22), bottom 20. Content width 252.
| # | Problem | Before |
|---|---|---|
| 1 | Side inset off grid, and not the same as top or bottom | 26 sides, ink 22 top, 20 bottom |
| 2 | Bottom tighter than the sides | 20 |
After: 24 on the sides and bottom, title box 20 from the top (ink 24): one optical margin all round. Content width 256, the same as a list popover. The card grows 6, from the top (its bottom keeps the 8 gap to the dock).

### Command Center (`command-center.png`)
Measured: width 308, pad 8, radius 32. Rows 48 (state tiles), 36 (volume, brightness, power, lock/sleep). Row gaps 6 inside a section and 10 between sections; columns 6 apart; network rows 4 apart.
| # | Problem | Before |
|---|---|---|
| 1 | Section break and in-section gap both off grid | 10 and 6 |
| 2 | Width differs from the cards it opens beside | 308 vs 304 |
| 3 | Column gap off grid | 6 |
After: 8 inside a section, 12 between sections, columns 8, width 304. The panel grows 6. Network rows 4 stay (a tight list).

### List popovers: app menu, quick links, Places, folder, volume, limits, moon (`menu.png`, `folder.png`)
All of them are `edge::list_layout` + `graphics::paint_list`. Measured: width 256, radius 24, pad 6, rows 36, hover capsule 6 in (244 wide, radius 18), text 18 in (6 + 12), right end of text 14 in (6 + 8). Gap to the dock 8.
| # | Problem | Before |
|---|---|---|
| 1 | Pad off grid; radius therefore 24 | 6 |
| 2 | Text starts 18 in, while the notch and Settings start at 16 | 18 |
| 3 | Hover capsule 6 in | 6 |
| 4 | Left and right text insets differ (shows on the Arabic folder names) | 18 left, 14 right |
After: pad 8, capsule 8 in (240 wide), text 16 from both edges (capsule + 8), radius 26 = 18 + 8, height `rows x 36 + 16`. Icons (folder, Places, mixer) start at 16 and text 8 after the 20 icon (unchanged). Quick links, Places and the moon popup are the same code, so they follow with no separate change (not captured; same geometry).

### Folder and group hover panels, app previews (`folder.png`, `preview.png`)
Folder hover panel: the list popover above (same fixes). App preview (r932, one window): panel 272 x 196, radius 26, an 8 inset raised tile (256 x 180), thumbnail well 8 in, title ink 17 from the panel, close button 32 at the tile's corner. Multi-window tiles 176 x 136 with 8 gaps, list fallback rows 36.
| # | Problem | Before |
|---|---|---|
| 1 | One-window preview reads as a thick black frame around a grey card (body ring 8 around the tile) | 8 ring |
| 2 | Thumbnail sits 22 in at the sides, 8 at the top (aspect fit) | 22 / 8 |
| 3 | Close button overlaps the thumbnail's corner | 4 in from the tile |
After (one window): the panel is the surface, as on every list popover: no inner tile, thumbnail and title keep their 16 margin. Multi-window previews keep their tiles (they separate windows); all their numbers are already on the grid. Close stays where it is (decision 6).

### Notices off the notch: the notice pill (`notice.png`)
Measured from `layout/notice_footer.rs` and the sleek-notices mock (no capture yet): row inset 10 and pad 6 (so disc and buttons land 16 from the body edge), disc 30, text at body x 56, buttons 28 high, 6 apart, 6 from the row end. Open-panel plate inset 24 (already moved to 16 by notch-spacing).
| # | Problem | Before |
|---|---|---|
| 1 | Button gap off grid | 6 |
| 2 | Disc 30, centred in 40 with 5 above | 30 |
| 3 | The 16 margin is reached as 10 + 6 | row inset 10, pad 6 |
After: row inset 8, pad 8 (still 16 from the body edge), disc 32 (4 above and below), text at 56 (unchanged), buttons 8 apart.

### Settings window (`settings.png`)
Measured (r941, client DIPs): rail 184, items 44, inset 12, icon 10 into the capsule, text 10 after the icon. Page margin 24 left, 24 + 14 gutter right. Title box 22 to 58, caption 60 to 78, search 24 to 56, tabs 84 to 116, content top 84 (or 128 with tabs). Card label 22 high + 6 gap, card pad 4, rows 42 (one line) or 52 (two lines), card gap 16, row inset 16, controls 32. Footer 52, Close 84 x 32 at 10 from the bottom.
| # | Problem | Before |
|---|---|---|
| 1 | Caption crowds the title, then a gap twice as big under it | title ink to caption 11, caption to first label 16 |
| 2 | Card label off grid and glued to its card | 22 + 6 |
| 3 | Row heights off grid and mixed | 42 / 52 |
| 4 | Toggle and picker column steps unevenly down the page | 42, 52, 41, 53 |
| 5 | Right margin wider than the left | 38 vs 24 |
| 6 | One-line rows in a two-line card look squashed | Mascot eyes 42 between 52s |
After: title box 24 to 56, caption 60 to 76, content top 88 (tabs 88 to 120, then 12); card label 20 + 8 (same total); rows 44 and 56 (control centred: 6 above and below in a 44 row); card right edge on the 24 margin, with the scroll thumb drawn inside that margin; footer 56 with Close 12 from the bottom. Rail: icon and text gap 10 to 12 (icon at 24, text at 56). Pages get about 10% taller and scroll a little more.

### Settings, compact (`settings-compact.png`)
Measured (r941 640 x 520): margin 16, picker 8 to 44, caption at 60, band 86, gap 6, right margin 16 + 14.
| # | Problem | Before |
|---|---|---|
| 1 | Picker 8 from the top, 16 from the sides | 8 |
| 2 | Caption floats: 20 above it, 8 below | 20 / 8 |
| 3 | Right margin wider than the left | 30 vs 16 |
| 4 | Mixed 42 / 52 rows | as above |
After: 16 all round, 8 between picker, caption, search and the first label; rows 44 / 56; card right on the 16 margin.

### Reminder editor (`reminder.png`, drawn from `remind_box.rs`)
Measured from code: 400 x 200 dialog, margin 16, label 20 at 16, field 30 high at 44 with a sunken hairline box (`WS_EX_CLIENTEDGE`), hint at 82, buttons 100 x 30, Set on the left and Cancel on the right.
| # | Problem | Before |
|---|---|---|
| 1 | Field and buttons 30 high (off grid), field drawn as a hairline box (the brand bans hairline boxes) | 30, `WS_EX_CLIENTEDGE` |
| 2 | Primary action on the left; every other ROQA surface puts it rightmost | Set left |
| 3 | 40 high status box for a one-line hint leaves a dead middle | 40 |
After: field and buttons 32 (field drawn as a filled capsule, no client edge); buttons right-aligned, Cancel then Set, 8 apart, Set filled Lamp (the one primary action); hint one line 8 under the field. The editor is a plain Windows dialog today; the capsule field and buttons reuse the Settings window's owner-drawn controls (`settings_window/draw.rs::draw_push`, the combo's capsule) rather than new drawing code.

### Other ROQA windows
- First-use hello, Shelf, notch pages, rail: covered by `notch-spacing.md` and `first-use.md`.
- Edge strip (tucked dock): `edge.rs` `MARGIN 8`, already on the grid.
- Volume/brightness/limits popovers: list popovers above.
- QR card, moon popup: list popovers with a hero row; their hero heights (`MOON_HERO`, `QR_HERO`) are derived from `ROW_H` and stay.

## Code map

Line numbers are from today's checkout; match on the symbol. Grep counts were taken on 2026-12-13.

| Surface | Where | Today | Change |
|---|---|---|---|
| Dock | `src/dock.rs` `PAD_DIPS 8`, `ICON_DIPS 40`, `SLOT_DIPS 56`, `HEIGHT_DIPS 64`, `BTN_DIPS 44`, `SEP_DIPS 8`, `GROUP_DIPS 10` (L27-L281); `button_dips` (Calendar 66, `TIMER_DIPS 86`) | on grid except 10, 66, 86 | `GROUP_DIPS` 10 to 8; separator room: the separator cell becomes `near` 12 + hairline + 12 measured from the neighbouring glyph's edge, i.e. `SEP_DIPS` stays 8 and the buttons beside it lose their inner 4 (see build order 2); Calendar 68, `TIMER_DIPS` 88 (`TIMER_LONG_DIPS` 96 stays). Tests: `dock.rs` width tests at L2216-L2239, L2304 |
| Group strip | `src/dock_strip.rs` `GAP_DIPS 8`, `RISE_DIPS 8`, `layout` uses the dock's widths | on grid | none of its own; follows the dock |
| Widget cards, group card | `src/dock_menu/card.rs` `WIDTH 304`, `INSET 26`, `TOP 18`, `BOTTOM 20`, `BUTTON 36`, `GAP 8` | 26, 18, 20 off | `INSET` 24, `TOP` 20, `BOTTOM` 24. Check `graphics/card.rs` hard-coded block widths that assume 252 (`a_tile_reading_fits_its_room` test) |
| Command Center | `src/dock_menu/command.rs` `WIDTH 308`, `PAD 8`, `gap()` (6, 10, 4, 8), `place` gutter `px(6)` | 308, 6, 10 off | `WIDTH` 304 (use `card::WIDTH`), `gap()` 6 to 8 and 10 to 12, gutter 8. Panel radius 32 in `graphics.rs::paint_list` stays |
| List popovers | `src/edge.rs` `LIST_W 256`, `ROW_H 36`, `LIST_PAD 6`, `list_layout`, `row_rect`; `src/graphics.rs::paint_list` radius 24, text `cell.left + 12`, right `cell.right - 8`, icon gap 8 | 6, 12 off | `LIST_PAD` 8; text `cell.left + 8` (so 16 from the panel); radius 24 to 26 (the comment there already says "row capsule 18 + list inset"). One constant change covers the app menu, quick links, Places, folder, volume, limits, moon and QR popups. Tests: `edge.rs` `row_at` tests |
| Folder / group hover panel | `src/preview/group.rs` layout (`px(8)` pad, rows `px(36)`, width 288) | on grid | text inset follows `paint_list` if it draws through it; else its own `+ 14` title inset (L574) to 8 |
| App preview | `src/preview/group.rs` L45-L155 (272 x 196, tile 256 x 180, well 8), title insets L551-L580 (`26`/`20` radius, `14`/`8`) | on grid | one-window: draw no inner tile (panel is the surface); title inset 14 to 8 when the tile is gone, so the title stays 16 from the panel |
| Notice pill | `src/layout/notice_footer.rs` compact `(10.0, row_height(), 6.0)` (≈L147), button gap `scaled(6.0)` (≈L171), disc 30 in `graphics/notice_footer.rs` | 10, 6, 30 off | `(8.0, row_height(), 8.0)`, gap 8, disc 32; `INSET` 24 is already moved to `PAD` by notch-spacing |
| Settings frame | `src/settings_window/view.rs::frame` (margin 24/16/12, title 22-58, caption 60-78, band 84/86, gap 12/6, gutter 14 outside the margin, foot 52/82, close `dh - 42`) | 22, 58, 78, 86, 6, 14, 42 off | title 24-56, caption 60-76, band 88 (compact: picker 16-52, caption 60-76, band 84), gap 12/8; `right = dw - margin` with the gutter inside the margin; foot 56, close `dh - 44`. Test `the_design_size_puts_every_part_where_the_spec_says` pins these |
| Settings rows | `src/settings_window/place.rs::place_at` (label 22 + 6, card pad 4, gap 16) and `row` (one-line `max(42)`, two-line `max(52)`, `px(10)`/`px(20)` paddings, `BOX 32`, `LIST_ROW 36`) | 22, 6, 42, 52, 10 off | label 20 + 8, one-line 44, two-line 56 (`px(12) + l + c` and `l + px(24)`), stacked rows keep their `px(8)` |
| Settings rail | `src/settings_window/draw.rs::draw_side` (`row.left + 12`, icon `+10`, text `+10`) | 10 off | icon `+12`, text `+12` |
| Reminder editor | `src/remind_box.rs::relayout` (margin 16, `line` 30, label at 16, field at 44, status at 82 high 40, buttons 100 x 30, Set left) | 30, 40 off; hairline field | `line` 32, status 20 high, buttons right-aligned Cancel then Set, gap 8; drop `WS_EX_CLIENTEDGE`/`WS_BORDER` and reuse the Settings owner-drawn push and capsule field |

### Shared module or not

Same values are duplicated across files, but each is a different thing with its own name: `8` is `dock::PAD_DIPS`, `edge::MARGIN`, `dock_strip::GAP_DIPS`, `command::PAD`, `card::GAP`, and `px(8)` in `preview/group.rs` and Settings; `16` is `layout::PAD`, `remind_box` margin and `px(16)` in Settings. They live in two unit systems (f32 DIPs in the notch, i32 DIPs with `dock::px` in the dock and popovers, scaled `px()` closures in Settings) and the window code is built from many local closures. A shared module would mean a new file plus a type bridge for three unit styles, and every surface would still keep its own named constant for its own role.

Recommendation: **no new module.** Use the existing names (`layout::PAD` for 16 in the notch, `edge::LIST_PAD` and `ROW_H` for popovers, `card::WIDTH` reused by the Command Center), change the off-grid literals, and add one test per surface family that asserts every inset and size it computes is a multiple of 4 at 96 dpi. That catches drift without new abstraction. Revisit only if a later change has to edit the same number in three places at once.

## Suggested build order (smallest and widest first)

1. **List popovers** (`edge::LIST_PAD` 6 to 8, `paint_list` text +12 to +8, radius 26). One constant and two numbers fix eight popups. Update `edge.rs` tests.
2. **Dock** (`GROUP_DIPS` 8, equal separator room, Calendar 68, Timer 88). Update the dock width tests. Second-monitor live check: hit targets and the tuck.
3. **Notice pill** (row inset 8, pad 8, gap 8, disc 32). Pairs with the notch-spacing build already in flight; same file.
4. **Command Center** (gaps 8/12, gutter 8, width 304) and **cards** (24/20/24). Pure geometry files with tests.
5. **Settings** frame and rows (header on 4s, rows 44/56, right margin inside 24, rail 12). Biggest visual change; update `view.rs` and `place.rs` tests; capture every page (r941 set) after.
6. **App preview** one-window surface (only after decision 5).
7. **Reminder editor** (only after decision 7).

Each step: `scripts\verify.ps1`, then a capture round of the touched surface on the second monitor, compared against the sheet.

## Owner decisions (recommendation first)

**Owner answer (2026-12-13):** yes to all 9.

1. **One text edge: 16 from every surface edge** (popovers move 18 to 16; cards and the Settings page are the roomy 24). Recommended. Alternative: keep 18 in popovers, which keeps the 2 DIP jump between the notch and its menus.
2. **List popovers: pad 8, radius 26.** Recommended (capsule + pad rule, as the code comment already says). Alternative: pad 4, radius 22 (denser, but the hover capsule then nearly touches the panel edge).
3. **Settings rows 44 and 56** (from 42 and 52). Recommended: one tap height across the dock, rail and Settings, and an even control column. Cost: pages about 10% taller. Alternative: 40 and 52 (pages slightly shorter, but a 32 control then has only 4 above and below).
4. **Settings right margin equals the left** (scroll bar drawn inside the 24 margin). Recommended. Alternative: keep the 14 gutter outside the margin.
5. **One-window app preview without the inner tile.** Recommended: it stops reading as a thick black frame and matches every other popover. Alternative: keep the tile (spacing is already on the grid).
6. **Preview close button stays over the thumbnail's corner.** Recommended (it is the window's own close spot, and moving it out costs 40 of width). Alternative: a 32 slot beside the title row.
7. **Reminder editor to ROQA's own controls** (capsule field, Set rightmost in Lamp, no hairline box). Recommended: it is the only ROQA window that still looks like a Windows 95 dialog, and the brand bans hairline boxes. Alternative: spacing only (30 to 32), keep the native look.
8. **Cards 24/20/24 and the Command Center 304 wide with 8/12 gaps.** Recommended: every popover then shares 256 content or 304 panel widths. Alternative: leave cards and the Command Center as they are (they are the closest to the system today).
9. **No shared spacing module**; per-surface named constants plus a multiple-of-4 test. Recommended (see above).

## Mock limits

The dock and the menu mocks move whole glyph columns and rows, so they are exact. The card mock does not show the 2 DIP side change; the Command Center mock does not show the 4 DIP narrower width or the 8 column gap; the Settings mocks shift the control column by 14 and re-space rows by 1 to 2 on each side of the row's centre, and the page below the fold is cut. The notice pill mock is moved from the sleek-notices spec mock (no capture of the built pill yet), and shows only the button gap. The reminder editor and the group strip are drawn from code, not captured. No live captures were taken (another worker was capturing).

## Line ceilings

`settings_window.rs` and `host.rs` are not touched. `layout.rs` (over 2,500, ceiling) is not touched by this spec beyond notch-spacing. `settings_window/place.rs` and `view.rs` only change numbers. No ceiling raise is expected.

## GSTACK REVIEW REPORT

| Runs | Status | Findings |
|---|---|---|
| plan-design-review (worker, headless) | DONE_WITH_CONCERNS | 9 owner decisions above; outside voices not run (worker brief: no sub-agents) |

VERDICT: spec ready for owner decisions; build after answers.

**UNRESOLVED DECISIONS:**
- Decisions 1 to 9 above await the owner.
