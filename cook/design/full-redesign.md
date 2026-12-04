# Full redesign plan: "One ladder" (branch `redesign/full-2026-12`, plan 2026-12-04)

Authority: AGENTS.md wins, then `cook/brand/BRAND.md`, then the existing specs in `cook/design/*.md` (they stay valid;
this plan only re-tunes the shared tokens they sit on). Units: DIP. Implement workers build to this and do not redesign.
Every brief names the rust-best-practices skill. Mock stills are still owed (this pass could write only this file):
a designer renders `full-redesign/before-after.png` per slice from the live capture tool before its implement worker starts.

## 1. Direction

### Diagnosis (from source, not opinion)
ROQA already obeys the brand's big rules (capsules, Lamp, three curves, one icon style). What reads as "not one
product" is the drift underneath, which the critics keep scoring as Coherence/Motion/Icons (r12: 8.2 / 7.8 / 8.0):
- **Tone drift.** Ink-over-body alphas in `src/graphics.rs` and `src/graphics/*.rs` use about 20 distinct values
  (0.07, 0.075, 0.08, 0.09, 0.10, 0.15, 0.18, 0.2, 0.22, 0.24, 0.25, 0.30, 0.38, 0.40, 0.45, 0.55, 0.6, 0.7 ...).
  Settings mixes its own card at ink 0.08 (`settings_window.rs::palette`), widget cards use `faint(.., 0.07)` and
  `faint(.., 0.09)` (`graphics/card.rs`). Surfaces sit at slightly different depths on every surface.
- **Type drift.** Literal sizes 9.5, 10, 10.5, 11, 11.5, 12, 13, 14, 15, 22, 24, 30, 34. Brand scale is
  caption 10.5, body 12, label/clock 13, title 15, time 28, timer 30. Size 11 alone appears 12 times.
- **Rhythm drift.** List menus use 34 high rows and a 23 radius (`edge.rs::ROW_H`, `graphics.rs::paint_list`);
  widget card buttons and Settings drop-down rows are 36 (`dock_menu/card.rs::BUTTON`, `settings_window/place.rs::LIST_ROW`).
- **Motion drift.** The dock show/hide slide runs 180 ms on `SETTLE` (`dock.rs::SLIDE_TIME`); the brand slide is
  240 ms on `SLIDE`. `host/interactions.rs::CLICK_THROUGH_TIME` re-declares 260 ms instead of `motion::SETTLE_TIME`.
- **Doc drift.** BRAND.md section 2 says the open panel is 420 x 140; the code and the rail spec use 360 x 128
  (`layout::NOTCH_EXPANDED`). The `layout.rs` grid comment still says "the panel's 28 radius" (it is 40).

### What changes visually, and why
The redesign is a **coherence pass, not a new look**: every surface (dock, notch, Settings, menus, notices) moves
onto one tone ladder, one type ladder, one row rhythm and the three curves. Visible results:
1. **Depth in three steps.** Body, raised (tiles, cards, Settings groups), selected (chosen chip, tab, row).
   Hover is raised plus one step. Same steps in all five themes; Light keeps its `ink_alpha` lift.
   Why: depth by fill only (brand: "separate with fill, not outline"), now identical everywhere.
2. **Four ink tiers.** Primary 1.0, secondary 0.62, tertiary 0.42, disabled 0.30 (`graphics.rs::DISABLED` today).
   Why: secondary text currently varies 0.55 to 0.70 between pages; one value reads calmer.
3. **Type on the brand scale only.** 11 becomes caption 10.5 (meta, units, footers) or body 12 (row text) by role;
   14 becomes 13 or 15 by role. Display sizes 22/24/34 stay as named heroes (see tokens) because they fit fixed
   tiles. Why: hierarchy by two weights and six sizes reads as designed; 1 px steps read as accidents.
4. **One row rhythm: 36.** List menus, card buttons, Settings drop-down rows all 36 high; list popover radius
   24 (row capsule 18 + inset 6). Why: menus and Settings feel like the same family; slightly more air.
5. **Dock arrives on `slide`.** 240 ms, the curve tabs and notices already use. Why: the dock and the notch
   finally move with one voice.

### Kept on purpose (do not reopen)
Capsule grammar; Lamp `#FFB454` / Light `#9A5200` and its accent-only list; the three curves and the notch springs;
eyes (`eyes.rs` BASE 9.5 x 18, GAP 25); icon style (`graphics/glyphs.rs` GRID 24, STROKE 1.75 per 20); notch
geometry (`NOTCH` 150 x 30 r15, `NOTCH_EXPANDED` 360 x 128 r40, `PAD` 16, `TILE_RADIUS` 14) because the rail spec's
fixed 40 DIP slots fit its 280 flat bottom exactly; dock geometry (`dock.rs` SLOT 56, ICON 40, HEIGHT 64, BTN 44,
`DOCK_GLYPH` 26) because `dock-more-apps` and `dock-control-grouping` fit logic depend on it; the dock's one-pixel
edge on dark wallpapers (functional, not a box; the brand exception stands); card shell 304 wide r40; five themes;
Settings layout from `settings-redesign.md`; no tooltips, no UIA, no idle timers, single UI thread, frames only while
a tween runs. No new dependency, font file, window, thread or timer in any slice.

## 2. Tokens (where they live, what changes)

| token | lives in | today | new |
|---|---|---|---|
| palette per theme | `src/theme.rs::Theme::palette` | as BRAND section 9 | unchanged |
| tone: `RAISED` | new `pub const` in `src/theme.rs` (beside `LAMP`) | 0.07 / 0.075 / 0.08 / 0.09 / 0.10 scattered | 0.08 |
| tone: `HOVER` | same | ad hoc | 0.12 |
| tone: `SELECTED` | same | 0.15 / 0.18 / 0.2 | 0.18 |
| tone: `ACCENT_WASH` | same (used by `Palette::rail_selected_ink`) | 0.22 literal | 0.22, named |
| ink: `SECONDARY` | same | 0.55 / 0.6 / 0.60 / 0.7 for secondary text | 0.62 |
| ink: `TERTIARY` | same | 0.38 / 0.40 / 0.45 | 0.42 |
| ink: `DISABLED` | `src/graphics.rs::DISABLED` | 0.30 | move to theme.rs, 0.30 |
| type: `CAPTION` 10.5, `BODY` 12, `LABEL` 13, `TITLE` 15, `TIME` 28, `TIMER` 30 | new consts in `src/graphics.rs` next to `TEXT_FONT`/`DISPLAY_FONT` | literals | named; heroes `HERO_S` 22, `HERO_M` 24, `HERO_L` 34 named, no others |
| list row | `src/edge.rs::ROW_H` | 34 | 36 |
| list width | `src/edge.rs::LIST_W` | 250 | 256 (keeps label room after the taller row's 12 + 12 padding) |
| list radius | `src/graphics.rs::paint_list` literal 23 | 23 | 24 |
| dock slide | `src/dock.rs::SLIDE_TIME` + `SETTLE` | 180 ms settle | `motion::PAGE_TIME` + `motion::SLIDE` |
| click-through fade | `src/host/interactions.rs::CLICK_THROUGH_TIME` | 260 literal | `motion::SETTLE_TIME` |
| volume ease | `src/host.rs::VOLUME_EASE` 120 ms | kept: it follows the wheel, a value tracking input, not a brand transition (comment says so) |

Rules for mapping a literal (every slice): only ink-over-body fills and ink text alphas move to a token. Shadows,
glass rim/sheen, motion fractions, eye lids, cross-fade progress and `0.0` stay literal. When a literal sits between
two tiers, take the tier of its role (rest fill = RAISED, pointer over = HOVER, chosen = SELECTED), never the nearer
number. Any value kept off-ladder gets a one-line `// off-ladder: <why>` comment.

## 3. Slices (in order; each builds and passes `scripts\verify.ps1` alone; push after each)

Status 2026-12-04: S1 to S5 implemented and committed on the branch (11 to 12 BODY upgrade skipped: every small size became CAPTION, so no tile can trim); S6 docs done, captures and the scored round still owed.

File-size guard: `graphics.rs` is 2,415 and `settings_window.rs` 2,421 lines against the 2,500 limit; slices touching
them must be net zero or shrink. `host.rs` (ceiling 4,960) and `layout.rs` (2,760) must not grow.

### S1. Tone ladder: tokens, Settings and widget cards
- Files: `src/theme.rs` (add `RAISED`, `HOVER`, `SELECTED`, `ACCENT_WASH`, `SECONDARY`, `TERTIARY`, `DISABLED`;
  `rail_selected_ink` uses `ACCENT_WASH`), `src/settings_window.rs::palette` (card mix 0.08 -> `RAISED`),
  `src/graphics/card.rs` (`faint` calls 0.07/0.09 and `lamp`/text alphas), `src/graphics.rs::DISABLED` re-exported
  from theme (delete the local const).
- Done when: `grep -n "0\.0[0-9]\b\|0\.1[0-9]\b" src/graphics/card.rs` shows no fill alpha; Settings groups and
  widget cards share one fill (pixel check: same RGB on Classic capture `cook/compare/<round>/` for a Settings group
  and the Weather card body); new theme.rs test: `SECONDARY` and `TERTIARY` ink read >= 4.5 and >= 3.0 on every
  theme body via `ink_alpha` (extend `every_theme_reads_its_secondary_ink_and_its_accent_on_the_body`).
- Risk: low. Light theme lift (`ink_alpha` powf 0.6) changes the effective value; the test covers it.

### S2. Tone ladder: notch, dock, notices
- Files: `src/graphics/tab_art.rs`, `src/graphics/media.rs`, `src/graphics/notice_footer.rs`,
  `src/graphics/limit_row.rs`, `src/graphics/readings.rs`, `src/graphics/ask.rs`, `src/graphics.rs::paint_slots`
  and `draw_button` (hover chip). Read spans only; grep the alpha literals per file.
- Done when: each listed file's fill/ink alphas are tokens or carry `// off-ladder:`; existing tests pass
  (`text_stays_readable_over_the_worst_backdrop_in_every_theme`, card/media tests); capture round
  (`cook\tools\run-capture.ps1 -Round r22`, background) shows no tile vanishing on Frosted/Liquid.
- Risk: medium. Glass themes composite tiles over a translucent body; a 0.07 -> 0.08 change is safe, a 0.25 ->
  0.18 selected chip may read weaker on Liquid: check `themes` stills, keep the old value with `off-ladder` if so.

### S3. Type ladder
- Files: `src/graphics.rs` (add the size consts beside `TEXT_FONT`; replace literals in `paint_list` 13.0 and the
  `Font {..}` sites at the lines grep finds), `src/graphics/tab_art.rs` (`font`/`display` callers),
  `src/graphics/card.rs::font` callers, `src/graphics/glyphs.rs::title` callers, `src/graphics/media.rs`.
- Mapping: 9.5, 10, 11 (meta, units, footer, captions) -> `CAPTION`; 11, 11.5 (row text, chip text) -> `BODY`;
  14 -> `LABEL` or `TITLE` by role; 22/24/34 -> named heroes; anything else gets `off-ladder`.
- Done when: `grep -rn "size: [0-9]\|font([0-9]\|display([0-9]" src/graphics*` returns only token names;
  `a_tile_reading_fits_its_room` and media title/clock tests pass; capture stills show no new ellipsis in Limits
  rows, compact notices (`notice-redesign.md` geometry) or rail names (`notch-rail.md`: `Weather` fits 40 + 8).
- Risk: medium-high. Text that grows 11 -> 12 can trim in fixed tiles; fall back to `CAPTION` for that role, never
  widen a tile in this slice.

### S4. One row rhythm for menus
- Files: `src/edge.rs` (`ROW_H` 36, `LIST_W` 256), `src/graphics.rs::paint_list` (radius 23 -> 24, fix its comment
  to "row capsule 18 plus inset 6"), `src/dock_menu.rs` tests that hard-code row pixels (`popup_layout`,
  `popup_row`, `visible_rows`, `fit_dpi`).
- Done when: list menu row 36 and radius 24 at 100/125/150 % (unit tests on `list_layout`/`row_rect`); the longest
  dock app menu still fits a 768-high work area via `fit_dpi` (existing fit test, add one at 768 if missing);
  anchored placement tests in `src/anchored*` unchanged and passing; live check on the second monitor that a menu
  opens above the dock without clipping.
- Risk: medium. Taller rows push long menus past small work areas; `fit_dpi`/`visible_rows` already scroll, verify.

### S5. Motion conformance
- Files: `src/dock.rs` (`SLIDE_TIME` removed, callers use `motion::PAGE_TIME` and `motion::SLIDE`; update
  `the_slide_timeline_starts_hidden_ends_settled_and_is_idle_afterwards`), `src/host/interactions.rs`
  (`CLICK_THROUGH_TIME` -> `motion::SETTLE_TIME`), `src/host.rs::VOLUME_EASE` (comment only: input-tracking exception).
- Done when: `grep -rn "Bezier(" src | grep -v motion.rs` is empty; no UI animation duration outside
  `motion.rs` except `VOLUME_EASE` and `dock_tuck.rs` delays (delays, not animations); fast motion still scales
  through `motion::time`; dock slide test asserts idle after `PAGE_TIME * 2`.
- Risk: low. The dock reveal is 60 ms longer; `dock_tuck` deadlines key off reveal end, run its tests.

### S6. Docs and the critic round
- Files: `cook/brand/BRAND.md` (section 2 panel 360 x 128; section 3 add the tone ladder; section 7 add the hero
  sizes and "no size outside the ladder"), `src/layout.rs` grid comment (28 -> 40 radius, no code change),
  `cook/ROUNDS.md` (one row), this file (mark slices done).
- Done when: a scored round (Sol 6.1 + Opus 5.5, `cook/RUBRIC.md`) on the pushed head with Settings pages after
  Notch captured; target Coherence and Motion >= 8.5, no dimension below r12.
- Risk: low; doc-only plus a capture run (about 6 min, background, second monitor).

Order rationale: tokens before their use (S1 before S2), colour before type (fewer moving parts per capture),
geometry (S4) after type so row text is measured at its final size, motion last because it is independent and tiny.

## 4. For the owner
No decisions needed to start. One to make after S2's stills: if Liquid glass's selected chip reads weaker at the
shared 0.18, keep the ladder (consistent) or let Liquid keep 0.25 (brighter). Recommended: keep the ladder.
