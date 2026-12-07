# Command Center redesign (dock Quick popover)

Designer spec, 2026-12-06. Same features as today, no new ones. Mock: `command-center.svg` (render: `command-center.png`), 100% scale, DIP, all seven themes. Not seen live; sample data. Builds on `widgets-command-center.md` (owner decisions there still stand: Airplane direct switch with fallback, Hotspot opens settings, Bluetooth read-only).

## What is wrong today (`src/host/command_center.rs`, `dock_menu.rs`, `graphics/dock_art.rs`)

- Six capsule tiles in a 2-column grid, then six plain 36 high list rows: volume, mute, brightness, power, lock, sleep. Two shapes (tile, bare row) and no sections.
- Volume and Mute are two rows; the slider has no glyph, so it reads as a list line.
- The Wi-Fi and Bluetooth pages are text lists ("Home  ·  Saved", a "Back" row, a heading row). Nothing says which row is connected or tappable.
- The "on" signal is a Lamp dot at the far right, away from the words it describes.

## Layout (panel 308 wide, pad 8, gap 6, 10 between sections; height 348)

Panel radius 32 (tile 24 = 32 minus pad 8; disc 16 = 24 minus inset 8; one grammar, nothing sharp). Keep today's 308 width; use the popup's existing panel radius if it differs.

| Block | y | Size | Content |
| --- | --- | --- | --- |
| Toggle grid | 8 | 2 x 3 tiles, 143 x 48, pitch 54 | Wi-Fi, Bluetooth, Airplane, Hotspot, Keep awake, Theme (today's order and set) |
| Sliders | 174 | 2 rows, 292 x 36, gap 6 | Volume, Brightness (the dock's own monitor) |
| Power | 262 | 292 x 36 | Power mode capsule, battery readout at the right |
| Actions | 304 | 2 tiles, 143 x 36 | Lock, Sleep |

- **State tile (48):** a 32 disc at inset 8 with the 18 px outline glyph (stroke 1.75); name 13 at x+48; state line 10.5 under it, ink 0.62. Wi-Fi and Bluetooth, when on, end in a 14 px forward chevron (ink 0.62), the existing 32 wide page target at the right edge.
- **Slider (36):** capsule track (today's painter and track tone), Lamp fill at 0.40 up to the level (never narrower than the disc), a 28 disc at inset 4 with a 16 px glyph (speaker for volume, muted speaker when muted, sun for brightness), name 13 after it, level 12 tabular right-aligned ("62%", "Muted"). The disc is the Mute button on Volume; the rest of the row is the slider (press, drag, wheel 3 and Shift 1, as the mixer rows work today). The separate Mute row goes away.
- **Power row (36):** battery glyph in a 28 disc, mode name 13, "82%, 120 min" at the right in 10.5 ink 0.62. Click cycles the mode, as today. No chevron: it does not open anything.
- **Action tiles (36):** disc 28, 16 px glyph, one word. Both close the popup, as today. One-word actions get 36, tiles with a state line get 48.
- Separation is space and fill only: no hairline, no outline, no section labels, no uppercase.

## Colour (all seven themes, surface and ink only change)

Ink laid over the body, from the tone ladder in `theme.rs`: rest tile 0.08, "on" tile 0.18, disc 0.10 (0.20 when on), pressed 0.18. Hover is today's Lamp wash 0.22 (the popup list grammar, kept). Lamp (Light `#9A5200`) appears only as: the selected indicator (a 6 px dot before the state text when on, replacing the far right dot), the slider fill (progress), and the hover wash. Glyphs stay ink (0.85 rest, 1.0 on): they do not turn Lamp, so six on tiles cannot shout. Text tiers 1.0 / 0.62 / 0.42 as in BRAND. Frosted and Liquid glass use the baked body alpha, never live blur.

## States

| Part | Rest | On | Hover | Pressed | Unavailable |
| --- | --- | --- | --- | --- | --- |
| State tile | ink 0.08, glyph 0.72 | ink 0.18, disc 0.20, Lamp dot, glyph 1.0 | Lamp wash 0.22 | ink 0.18, disc scaled to 0.94 | radio missing: tile absent (today's rule), the last odd tile spans both columns; read still pending: ink 0.30, no hover, no press |
| Slider | track + fill | n/a | disc brightens (ink 0.30) | row follows the pointer, capture as today | "Brightness unavailable" or "No sound device": track at 0.08, no fill, ink 0.42, no press (today's Label rows, drawn as a quiet capsule) |
| Muted | fill drops to 0.16 (today's dimmed accent), glyph muted, level reads "Muted" | | | | |
| Power, Lock, Sleep | ink 0.08 | n/a | Lamp wash 0.22 | ink 0.18 | Power absent when `quick::mode()` is `None` (today) |

Busy refusal keeps today's notice, "Still busy. Try again."

## Pages (Wi-Fi, Bluetooth)

The body swaps for a page in the same panel and width; the height follows the rows (scrolls past the screen as today).

- **Header (48):** capsule with a 32 back disc (back chevron) and, stacked, the title 15/600 ("Wi-Fi", "Bluetooth") and a 10.5 caption ("Saved networks in range", "Paired devices"). The whole header is Back. It replaces today's Back row plus heading row.
- **Row (44, gap 4):** disc 28, glyph, name 13, caption 10.5 ("Connected", "Saved", "Connected, 80%"). Connected row: tone 0.18 and a 6 px Lamp dot at the right. A saved Wi-Fi row connects on click: hover shows the Lamp wash and the word "Connect" at the right (12, ink 0.62). Bluetooth rows and the connected Wi-Fi row are read-only: no hover, no press.
- **Footer (36):** "More networks" or "Add a device", a forward chevron at the right, 8 above it. Opens Windows' own screen, as today.
- **States:** reading = three quiet 0.06 capsules (static, no shimmer, no timer) and the caption "Reading networks" or "Reading devices"; empty = caption "No saved networks nearby" or "No paired devices reported" (today's copy); refused = a 28 high 0.18 capsule "Couldn't connect." above the rows, cleared on the next answer.

## Motion (only settle, pop, slide; frames only while one runs)

- Tile on or off: fill and disc tone cross-fade on **settle** (260 ms); the Lamp dot appears on **pop** (360 ms). Pressed disc scale returns on **pop**.
- Slider fill follows the pointer instantly (dragging is not animated); a value set by wheel or by Windows eases on **settle**.
- Page change: the old body slides 16 px left and fades out, the page slides in from 16 px right, both on **slide** (240 ms); Back reverses it. The popup open and close motion is the existing one. Fast-motion setting scales times as everywhere.
- Nothing runs while the popup is closed. The reading placeholders do not animate.

## Copy (7 words or fewer, no new strings)

Kept: Wi-Fi, Bluetooth, Airplane, Hotspot, Keep awake, Theme, On, Off, Open settings, Volume, Brightness, Muted, Lock, Sleep, Balanced (mode names), "Saved networks in range", "Paired devices", "Connected", "Saved", "Connect", "More networks", "Add a device", "Reading networks", "Reading devices", "No saved networks nearby", "No paired devices reported", "Couldn't connect.", "No sound device", "Brightness unavailable". The page titles reuse the tile names. The `Back` text and the separate `Mute`/`Unmute` words go away.

## Mapping to existing types, and the smallest src change

Existing types are kept: `Item::QuickTile(Quick, selected, details)`, `Item::Quick(..)`, `Item::Level`, `Item::Label`, `Item::Pair`, `Quick`. State tiles, Power, Lock, Sleep, Back and the network rows all stay `QuickTile` or `Quick` items. `command_center.rs` row building changes only in text and order; `press_command` and `network_answers` do not change.

Do in this order, each step passes `verify.ps1`:

1. **Painter only (smallest, most of the look), `graphics/dock_art.rs`, `graphics.rs`:** `quick_tile` draws the 32 disc, moves the on indicator to a dot before the state text, drops the right dot (keep the chevron). The Level row draws the glyph disc and keeps its fill and percent. No layout change; today's grid and rows stay. Add glyphs `Lock` and `Power` (two paths in `glyphs.rs`; speaker, muted, sun, battery, back, forward, Wi-Fi, Bluetooth, airplane, hotspot exist). Volume's glyph picks speaker, low speaker or muted from the level.
2. **Layout, `dock_menu.rs` (`popup_layout`, `popup_row`):** replace the leading-run grid with a small flow layout: state tiles 143 x 48 in pairs, Level rows 36 full width, Power row 36 full width, Lock and Sleep 143 x 36 as a trailing pair, 10 between sections. Mute row removed from `command_rows`; the icon zone of the Volume Level row sends the existing `Event::Mute` path (today only rows that have an app icon do, `WM_LBUTTONDOWN` under `is_level`); give the command popup's volume row that behaviour with one flag rather than a new item. Power row text becomes "mode\tbattery". An odd last tile spans two columns. Existing popup tests for the grid change with it.
3. **Pages:** Back row and heading become one header row (`Quick::Back`, text "title\tcaption"). Network rows draw as tiles: add one inert variant `Quick::Row(bool)` (true = Wi-Fi glyph, false = Bluetooth glyph; selected = connected) for read-only rows; connectable rows keep `Quick::Connect(i)` drawn as a tile. Footer links become wide tiles with the forward chevron. `Item::Pair` is no longer used by `page_rows`. Update `page_rows` and its test.
4. **Page slide (optional, last):** crossfade plus 16 px slide between the two row sets on the slide curve, modelled on `card::slide_week`. Skipping it leaves today's instant swap; the rest still ships.

New draw code: disc and indicator in `quick_tile`, slider glyph disc, header row, row tile mode, two glyphs, optional slide. No new timer, thread, curve, setting or store key. `host.rs` and `graphics.rs` must not grow past their ceilings: the deleted Mute row, `Pair` page rows and old right-dot code pay for it; say so in the report if a ceiling moves.

## Effort

Step 1 small (about half a day, ~120 changed lines). Step 2 medium (a day, mostly hit-testing and tests). Step 3 small to medium (half a day). Step 4 medium and skippable. Whole redesign about 2 to 3 days with a second-monitor live pass.

## Live check (second monitor)

Hover and click every tile; Wi-Fi and Bluetooth chevrons open pages and Back returns; connect a saved network and a refused one; drag volume and brightness, mute from the disc, wheel on both; Lock and Sleep close the popup; Airplane off and on; popup holds the dock open and closes 180 ms after leaving; check all seven themes and 125, 150, 200% DPI (disc and glyph sizes scale as `dock::px`); odd tile counts (no Bluetooth radio); no sound device; brightness unreadable.

## Open

- Brightness for other monitors stays in the Brightness button's popup, as in `dock-sliders.md`.
- Disc glyphs stay ink, not Lamp, to keep one accent. If the owner wants lit glyphs for on tiles, BRAND section 6 allows "stroke = accent when active" but it would put six Lamp icons in one panel.
