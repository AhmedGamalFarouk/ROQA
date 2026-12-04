# ROQA Widgets Redesign (Gemini)

Design spec only. No `src/` edits, no Cargo files or scripts touched, no commits.
Authorities: [AGENTS.md](file:///G:/Code/ROQA/AGENTS.md), [BRAND.md](file:///G:/Code/ROQA/cook/brand/BRAND.md), [widgets.rs](file:///G:/Code/ROQA/src/widgets.rs), [dock_widgets.rs](file:///G:/Code/ROQA/src/host/dock_widgets.rs).

## Mock stills
Rendered from [mock.html](file:///G:/Code/ROQA/cook/design/widgets-gemini/mock.html) at 2× DPI in Segoe UI Variable:
- [01-dock-widgets.png](file:///G:/Code/ROQA/cook/design/widgets-gemini/01-dock-widgets.png) — Dock widget tiles: today vs redesign, states (hover, >1h prayer, water goal, paused timer), and 5 themes.
- [02-dock-popups-before-after.png](file:///G:/Code/ROQA/cook/design/widgets-gemini/02-dock-popups-before-after.png) — Dock widget popups: current generic `dock_menu` text lists vs bespoke companion capsule cards.
- [03-popup-states-and-themes.png](file:///G:/Code/ROQA/cook/design/widgets-gemini/03-popup-states-and-themes.png) — Key states (0/8 & 8/8 Water, paused Timer, Calendar `Today` jump, rain warning) and 5 themes + Moon harmony.
- [04-notch-widgets-and-eyes.png](file:///G:/Code/ROQA/cook/design/widgets-gemini/04-notch-widgets-and-eyes.png) — Notch widget pages (Rain & Adhan eye moods), `tabs::glance` Water pill, and optional `Today` 3-tile notch card.
- [05-motion-and-specs.png](file:///G:/Code/ROQA/cook/design/widgets-gemini/05-motion-and-specs.png) — Dock widths, glyphs, motion curves, and zero-idle performance contract.

---

## 1. Critique: what lacks character today

1. **Dock tiles feel flat and have mismatched icons** (`src/graphics.rs::draw_button`, `src/dock.rs::button_width`):
   - At rest, tiles sit directly on the dock with no capsule backing, blending into system buttons.
   - `Weather` hardcodes `Glyph::PartlyCloudy` regardless of live condition; `Calendar` uses `Glyph::Widgets` (3 squares); `Water` uses `Glyph::Drizzle` (a raincloud) instead of the brand droplet in `cook/brand/board.png`; `System` reuses `Glyph::Drive` (identical to `Places`).
   - `Prayer` passes `"Fajr in 9 h 4 min"` into a `108 DIP` cell, clipping/truncating on long waits.
   - `Water` and `Timer` show plain text without any progress cue.
2. **Dock popups fell back to plain 220 DIP text lists** (`src/host/dock_widgets.rs::widget_rows`):
   - `Weather` is 4 plain text rows with no icon, range, or forecast strip.
   - `Prayer` is 5 identical rows with no next-prayer highlight, Lamp dot, countdown header, or sun arc.
   - `Calendar` stacks 10 rows (~352 DIP tall) with `"Previous month"` / `"Next month"` text buttons at the bottom, blank neighbor-month cells, and no `Today` jump or Lamp pill behind today.
   - `Water` and `Timer` reuse the AI `limit_row` bar + stacked text menu rows instead of playful water pips or a hero countdown with side-by-side capsule buttons.
   - `System` renders 4 plain text pairs with `"Measuring"` on open and no bars.
3. **Notch widgets & mascot connection**:
   - `Tab::Widgets` is disabled (`tabs.rs::available()`) leaving unused `WIDE_W`/`WIDGETS_PAGE`/`WIDGETS_TALL` constants in `layout.rs`, while Water/Calendar/System have no notch presence when the dock is tucked.
   - Notch `Weather` and `Prayer` pages do not drive mascot moods (`Rain`, `Adhan`), and `tabs::glance` on idle Media floats as unframed text without Water.

---

## 2. Dock Widgets (Tiles + Popups)

### 2.1 Dock bar tiles (`src/dock.rs`, `src/graphics.rs`, `src/graphics/glyphs.rs`)
All 6 widget tiles sit in `Button::tail` as **36 DIP tall resting capsules** (`r = 18`, horizontal inset `2 DIP` inside the cell so adjacent capsules have a `4 DIP` gap).
- **Resting fill**: `ink 0.07` (Classic, Midnight, Frosted, Liquid), `ink 0.055` (Light).
- **Hover fill**: `accent 0.22 * hover` (`settle` 260 ms) + `1 DIP` upward capsule lift / `1.04×` icon micro-scale on `pop` (360 ms). **No tooltips.**
- **Typography**: `12.5 DIP` Segoe UI Variable Text SemiBold (`600`), tabular numerals (`tnum`), `9 DIP` left pad -> `20 DIP` glyph -> `6 DIP` gap -> reading -> `10 DIP` right pad.

| Tile | Cell width | Glyph (`20 DIP`, `1.75` stroke) | Dock reading | Accent use at rest |
|---|---:|---|---|---|
| **Weather** | `72 DIP` | `Glyph::weather(view.icon)` (dynamic) | `29°` (or `-12°`) | None |
| **Prayer** | `104 DIP` | `Glyph::Prayer` | `Asr 12m` (`<1 h`), `Fajr 5:01` (`>=1 h`) | None |
| **Calendar** | `88 DIP` | `Glyph::Calendar` (replaces `Widgets`) | `Tue 1` | None |
| **Water** | `72 DIP` | `Glyph::Water` (new droplet, `board.png` #10) | `3/8` (`drank/goal`) | `2.5 DIP` Lamp micro-bar under text (`x=34..right-10, y_bottom-4`); `5 DIP` Lamp dot when `drank >= goal` |
| **System** | `44 DIP` | `Glyph::System` (new gauge arc + needle) | Glyph only | None (zero idle sampling) |
| **Timer** | `88 DIP` | `Glyph::Timer` (shown only when running/paused) | `18:04` (`timer::clock`), `0.56` ink if paused | `2.5 DIP` Lamp progress bar under text (muted `ink 0.40` if paused) |

*New glyphs (`src/graphics/glyphs.rs`, 24-unit grid matching existing `STROKE`)*:
- `Glyph::Water`: `"M12 3.2C9.2 7 6 10.6 6 14.2a6 6 0 0 0 12 0C18 10.6 14.8 7 12 3.2zM9.6 14.5a2.6 2.6 0 0 0 2.4 2.4"`
- `Glyph::System`: `"M4.5 16.5A8 8 0 1 1 19.5 16.5M12 13l3.6-3.6M12 13.5a1.2 1.2 0 1 0 0.01 0"`

### 2.2 Bespoke Dock Widget Popups (`src/dock_menu.rs`, `src/graphics/widget_cards.rs`)
Reuse `dock_menu::Menu` window, `place` positioning, `open_hover` ownership, and `reveal` curve (`0.94 -> 1.0`). Replace generic `list_layout` rows for `Button::WIDGETS` with bespoke **`r = 24` cards** (`12 DIP` padding, `r = 14` inner tiles, `32 DIP` capsule action buttons `r = 16`):

1. **Weather (`276 × 148 DIP`)**:
   - Top row: `28×28` dynamic `Glyph::weather(view.icon)` + `28/600` Display temp left; right-aligned City (`13/600`) + `"Clear · 31° / 19°"` (`11/400`, `ink 0.58`).
   - Forecast tile (`r = 14`, `ink 0.07`, `62 DIP` tall): `count.clamp(1, 4)` equal columns (`7 pm` / `14×14` icon / `29°`) — zero blank 4th slot on 3-hour fixtures.
   - Footer (`11/400`): `"Rain in 40 min. Pack a coat."` (`ink 0.64`) when `weather::rain_soon` is `Some`, else `"Open-Meteo · updated 2 h ago"` (`ink 0.58`).
   - Error/no-city state: `"No weather yet. Trying again soon."` + solid Lamp `"Open settings"` capsule if `set_city`.

2. **Prayer (`252 × 230 DIP`)**:
   - Header: `"Asr in 12 min"` (`14/600`) left; Hijri date `"21 Jumada II"` (`11/400`, `ink 0.58`) right.
   - Compact **Sun Arc** (`228 × 22 DIP`): 5 prayer stops + single Lamp sun halo (`r=7` `0.22` + `r=3.5` solid) at `view.sun`.
   - 5 Prayer capsules (`28 DIP` tall, `r = 14`, `3 DIP` gap): Past `0.45` ink, Current `ink 0.07` fill + `0.92` ink, **Next** `ink 0.12` fill + `600` ink + **`6 DIP` Lamp dot** on right.

3. **Calendar (`252 × 238 DIP`)**:
   - Header (`28 DIP`): `"December 2026"` (`14/600`) left; `24×24` `<` and `>` discs (`ink 0.07`, `r = 12`) right, with a `22 DIP` `"Today"` capsule (`ink 0.12`, `10.5/600`) inserted between `<` and `>` **only when viewing a month other than today's**.
   - Weekdays: `Mo Tu We Th Fr Sa Su` (or `Su..Sa` per `week_sunday`) in `10.5/500`, `ink 0.48`, sentence case.
   - 6×7 Grid (`26×26` cells, `r = 13`): current-month days `12/500` `ink 0.90`; neighbor-month days (`inside == false`) `ink 0.25` instead of blank spaces; **Today** = solid **Lamp `26×26` capsule** with `on_accent` ink (`#14161A` dark / `#FFFFFF` Light).

4. **Water (`248 × 148 DIP`)**:
   - Header: `"3 of 8 glasses"` (`14/600`) left; `"750 ml"` (or `"Goal 2,000 ml"` when 0) right (`11/400`, `ink 0.58`).
   - **Playful Glass Pips** (`height 20 DIP`): When `goal <= 12`, `goal` equal `r = 7` capsule tumblers (`5 DIP` gap), filled ones in Lamp (`on`), empty in `track`. Adding a glass triggers `pop` (`360 ms`, `0.85 -> 1.06 -> 1.0` scale) on the newly filled pip. When `goal > 12`, renders one `10 DIP` Lamp progress bar.
   - Companion line (`11/400`, `ink 0.64`): state-driven (see Copy table).
   - Action row (`32 DIP`, `r = 16`): Primary solid Lamp **`Add a glass`** (`Add another` in `ink 0.12` once goal met so it calms down) + secondary `32×32` `−` disc (`WidgetAction::WaterRemove`, hidden at `0`).

5. **System (`256 × 176 DIP`)**:
   - Header: `"System"` (`14/600`) left; `"Live while open"` (`11/400`, `ink 0.58`) right.
   - Three meter rows (`Processor`, `Memory`, `Disk C:`): label + tabular readout (`14%`, `6.2 of 16 GB`, `212 of 476 GB`) above a `5 DIP` capsule bar (Lamp fill on `track`, transitions on `settle` 260 ms; `"Reading"` at `0%` before first delta arrives).
   - Network footer pill (`26 DIP`, `r = 13`, `ink 0.07`): `"Network"` left, `"↓ 2.4 MB/s  ↑ 0.4 MB/s"` right (`11.5/600` tabular).

6. **Timer (`248 × 136 DIP`)**:
   - Header: `"Focus · 1 of 4"` (or `"Timer"`) left; `"+1 other"` or `"Paused"` right (`11/400`, `ink 0.58`).
   - Hero: `28/600` Display countdown (`18:04`, `ink 0.55` when paused) + `"left"` (`11/400`, `ink 0.58`).
   - `6 DIP` Lamp bar (segmented `4:2:4:2:4:2:4:3` for Focus, dimmed `0.50` Lamp when paused).
   - Side-by-side `32 DIP` capsules (`6 DIP` gap): Running = solid Lamp **`Pause`** + neutral **`+5 min`**; Paused = solid Lamp **`Resume`** + neutral **`Cancel`**.

7. **Moon & Limits Harmony**: Unify popup radius to `24 DIP` (`moon.rs`, `limit_row.rs`); Limits adds a quiet `"Updated just now"` footer (`10.5/400`, `ink 0.45`).

---

## 3. Notch Widgets & Companion Character

### 3.1 Notch widget pages (`src/graphics/tab_art.rs`, `src/tabs.rs`, `src/eyes.rs`)
- **Mascot mood links (zero extra timers)**:
  - **Weather**: When `view.icon` is `Drizzle | Rain | Storm`, panel header eyes switch to `eyes::Mood::Rain` (`dy +2`, `top_lid 0.4`). Footer shows `"Rain in 40 min. Pack a coat."` when `rain_soon` is `Some`.
  - **Prayer**: Within 15 min of the next prayer, header eyes adopt `eyes::Mood::Adhan`. Next-prayer chip keeps the `14×3` Lamp dash below it.
  - **Timer**: Header eyes keep `toward = -5.0` lean while running; on timer completion (`view.done`), eyes show `Happy` + single `700 ms` `Wave` (`Pose::Wave`, `pop` curve, no loop) above `"Round done. Rest a little."`.
- **Media idle Glance pill (`src/tabs.rs::glance`, `tab_art.rs`)**:
  - Extend `glance` priority: `Timer -> Prayer (<= 30m) -> Water (when goal < target & dock tucked or water enabled) -> Prayer (> 30m) -> Weather`.
  - Draw the glance readout as a touchable **`22 DIP` capsule pill (`r = 11`, `ink 0.09`)** centered under the resting eyes with a `14×14` Lamp-tinted glyph (droplet / sunrise / sun / timer). Clicking Water glance logs `+1` glass immediately with a `pop` eye hop.

### 3.2 Retired `Tab::Widgets` vs Optional `Today` Notch Card
- **Option 1 (Recommended — honors 2026-11-24 decision)**: Keep `Tab::Widgets` retired; delete unused `WIDE_W = 420.0`, `WIDGETS_PAGE = 140`, `WIDGETS_TALL = 164` from `src/layout.rs`.
- **Option 2 (If owner wants Water/Calendar/System inside Notch too)**: Re-enable `Tab::Widgets` renamed **`Today`** inside the **existing `360 × 128` plain notch** (no 420-wide resize): three `104 × 76 DIP` (`r = 14`) tiles (`Water` with inline `+1` Lamp pill, `Calendar` with Hijri date, `System` sampled only while open). Shown in [04-notch-widgets-and-eyes.png](file:///G:/Code/ROQA/cook/design/widgets-gemini/04-notch-widgets-and-eyes.png).

---

## 4. Motion (Three Curves Only)

| Trigger | Curve (`src/motion.rs`) | Duration | `--fast` (Reduced motion) |
|---|---|---|---|
| Dock hover background, popup reveal, System bar delta | `SETTLE` (`0.2, 0.9, 0.3, 1.0`) | `260 ms` | `156 ms` |
| Dock widget lift, Water pip fill, Media glance `+1` wave | `POP` (`0.34, 1.45, 0.5, 1.0`) | `360 ms` | `216 ms`, overshoot clamped to `1.0` |
| Calendar month `<` / `>` / `Today` flip, Weather hours/days | `SLIDE` (`0.3, 0.0, 0.15, 1.0`) | `240 ms` | `144 ms` |
| Collapsed timer ring | `motion::breath()` | `3.2 s` | Steady `0.60` alpha |

---

## 5. Copy Table (<= 7 words, sentence case, no `!` / `—` / emoji)

| Surface | State | Copy | Words |
|---|---|---|---|
| Water popup | `0` glasses | `Start with a fresh glass.` | 5 |
| Water popup | `1..half` | `Off to a calm start.` | 5 |
| Water popup | `half..goal-1` | `Past halfway. Keep going.` | 4 |
| Water popup | `goal - 1` | `One more glass for today.` | 5 |
| Water popup | `>= goal` | `Goal reached. Nice work today.` | 5 |
| Water popup | Action (before / after goal) | `Add a glass` / `Add another` | 3 / 2 |
| Weather popup & notch | `rain_soon` active | `Rain in 40 min. Pack a coat.` | 7 |
| Weather popup | Error / loading | `No weather yet. Trying again soon.` | 6 |
| Prayer popup | Unavailable | `No prayer times here today.` | 5 |
| Calendar popup | Jump button (off-month) | `Today` | 1 |
| System popup | Header / initial sample | `Live while open` / `Reading` | 3 / 1 |
| Limits popup | Footer | `Updated just now` | 3 |

---

## 6. States Matrix & Five Themes
- **Five themes**: Only surface (`body`, `tile`, `track`) and ink (`ink`, `accent` `#FFB454` vs Light `#9A5200`, `on_accent` `#14161A` vs Light `#FFFFFF`) change. Frosted/Liquid keep baked rims (`rim`), zero live blur.
- **Narrow dock**: Existing `Buttons::fit_widgets` drops trailing widget capsules cleanly from right to left; smaller `72 DIP` Weather/Water widths let one extra widget fit before truncation.
- **RTL**: `dock::span` mirrors widget capsule order and text/glyph side automatically (`glyph` stays on leading edge of reading).
- **Dismissal & focus**: Bespoke popups keep `dock_menu` ownership (`host/interactions.rs`), closing `180 ms` after leave, holding dock open while hovered, and updating in place (`update_rows` equivalent) without jumping on `+1` Water, `Pause`/`Resume`, or `MonthBack`/`Next`.

---

## 7. Performance Contract
- **Zero idle timers or background polling**: `System` reads CPU/Memory/Disk/Network on `roqa-system-reading` worker at `1 s` **only while the System popup (or Option 2 `Today` tab) is open**, then drops `Stats` on close (`host/dock_widgets.rs::refresh_stats`).
- **Timer**: `next_wake` schedules `1 s` boundary ticks **only while a countdown is running and visible** (dock chip or open popup/notch). Paused = `0` wakes.
- **Weather / Prayer / Water / Calendar**: Pure minute/event-driven repaints; `month_grid` computes in nanoseconds with zero allocations.
- **Frames only while animating**: Every `Tween` (`pop`, `settle`, `slide`) stops the frame loop the instant `now >= end`. Hidden surfaces skip animation work.

---

## 8. What to Build First (Smallest Slices)
1. **Dock glyphs & tile capsules**: Add `Glyph::Water` and `Glyph::System` in `src/graphics/glyphs.rs`; update `src/dock.rs::button_width` (`72/104/88/72/44/88`), `src/host/dock_widgets.rs` readings (`Asr 12m` / `Fajr 5:01`, `3/8`), and `src/graphics.rs::draw_button` (resting `36 DIP` capsule, dynamic Weather icon, Water/Timer `2.5 DIP` Lamp bars).
2. **Bespoke widget popup cards**: Add `src/graphics/widget_cards.rs` + `Item::WidgetCard` in `src/dock_menu.rs` (Calendar `<` / `>` / `Today` header buttons + `26×26` Lamp today circle; Water `pips` + `Add a glass` / `−`; Timer hero + segmented bar + side-by-side buttons; Weather hero + dynamic `168/n` strip; Prayer countdown + sun arc + Lamp dot; System 3 bars + Network pill).
3. **Notch character & Glance bridge**: Wire `Mood::Rain` / `Mood::Adhan` / `Pose::Wave` in `src/graphics/tab_art.rs`, add Water to `src/tabs.rs::glance`, and wrap the idle Media glance line in a clickable `22 DIP` capsule.
4. **Cleanup or Option 2**: Remove dead `WIDE_W`/`WIDGETS_PAGE`/`WIDGETS_TALL` from `src/layout.rs` (Option 1), or build `Today` 3-tile tab (Option 2) per owner choice.

---

## 9. Open Decisions for the Owner
1. **Notch Widgets (`Tab::Widgets`)**: Keep it retired and add Water to Media's idle Glance pill (Option 1, recommended), or bring it back as the `360 × 128` 3-tile `Today` tab (Option 2)?
2. **Dock Water reading**: Use compact `3/8` (saves `14 DIP` on the dock) or keep `3 of 8`?
