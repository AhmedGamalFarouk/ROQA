> **Superseded 2026-12-04 (owner):** the fixed-slot rail below was rolled back. The rail is main's again: quiet glyphs at rest, the hovered and the selected tab open into glyph and name (`layout::rail_width`, `RailFx::expansion`). Press-and-release on the same tab still selects. Keep this file as history only.

# Notch tab rail: hover moves nothing (design spec, 2026-12-03)

Authority: AGENTS.md, `cook/brand/BRAND.md`, `notch-character.md` (owner decision 6: name only the current tab).
Mock: `notch-rail/mock.html` (`#compare`, `#counts`, `#dpi`, `#themes`). Stills at real size: `notch-rail/compare.png`, `counts.png`, `themes.png`, `dpi-100.png`, `dpi-125.png`, `dpi-150.png`.

**Owner decision:** approve fixed 40 DIP slots, where hover shows no name and the current tab shows its name instead of its glyph.

## Problem
`layout::rail_width` grows a hovered glyph from 16 to 86 DIP and `rail_size`/`rail_bounds` re-centre the rail, so every tab shifts while the pointer travels (35 DIP in r21 `13-rail-hover.png`), and `rail_tab_at` hits the moving widths. Clicking also moves tabs: the new tab grows to 86, the old shrinks to 16.

## Decision: equal fixed slots (Sol), 40 DIP
- Nothing moves on hover or on a click. The handle has one width for a given tab count, and every slot keeps its place. Opus's R2 (active 86, others 16) fixes hover but still moves up to five tabs 70 DIP on every click, and its 26 DIP targets stay small.
- Targets grow from 26 to 40 DIP. Paint and hit test use the same cells.
- Rejected: showing the hovered tab's name in the page title. The title would flicker during a sweep and name a page you are not on. It also sits 100 DIP from the pointer and breaks the owner's "title stays" lock (2026-11-24).
- 40, not Sol's 44: seven 44s (plus padding) make a 324 DIP handle that overhangs the panel's 280 DIP flat bottom (360 body minus two 40 radii) and reads as a shelf (`compare.png`, top right, shows the same overhang today with 7 tabs). Seven 40s are exactly 280.

## Geometry (DIP; scale with `layout::scaled`)
| part | value |
|---|---|
| handle | width 40 n (2 tabs 80, 7 tabs 280), height 32, centred under the body, bottom radius 16, ears 3 (unchanged) |
| slot | 40 x 24, starting 4 below the handle top; slot i starts at `i * 40` from the handle's left edge with no end padding or gaps |
| hit area | slot x range, full handle height (the 4 above and below belong to the slot) |
| glyph | 16 x 16 outline, centred in the slot (was 14) |
| name | the current tab's name, centred in the slot. Caption 10.5, weight 600 (as today). Widest is `Weather` at 40.2, so a name may spill up to 8 into a neighbour's empty margin. Never clip it to the slot |
| hover fill | capsule 30 x 22 centred in the slot, radius 11 (tile rule: handle 16 minus inset 5). It stays clear of the end corners |
| dash | Lamp 14 x 3, radius 1.5, 1.5 above the handle's bottom edge, centred on the current slot (unchanged) |

Hover and selection animate ink, fill and the dash, not the slots. During the notch's own opening or closing, the rail fits the body's current flat bottom. Narrow work areas use the notch's existing scaling.

## States
| state | slot shows | ink | fill |
|---|---|---|---|
| rest | glyph | `ink` at .55 (was .45; rubric called the small glyphs faint) | none |
| hover | glyph | `ink` at 1.0 | `ink` at .10 |
| pressed | same as hover | 1.0 | .10; the existing dash press squash only on the current slot |
| current | name, no glyph | `rail_selected_ink` at 1.0 | none (fill means hover, not current) |
| current + hover | name | 1.0 | none (already current) |

Press and release must land on the same slot to select; press on one slot and release on another does nothing. One tab: no rail (unchanged).

## Motion (`src/motion.rs` only, frames only while running, `--fast` x0.6)
- Hover in and out: fill alpha and glyph ink on `settle` (260 ms). No size change.
- Click: dash slides from the old slot centre to the new one on `slide` (240 ms) through the existing `ind` tween, with the existing `pop` on landing. The old slot's name fades to its glyph and the new slot's glyph to its name, both on `settle`.
- Panel open/close: the handle grows with `reveal` as today.

## Cases checked in the stills
- 2 tabs (`counts.png`): 80 DIP handle, name and one glyph.
- 7 tabs: 280 DIP, last slot named (`Today`), hover on a neighbour of the widest name (`Weather`).
- DPI: slots are 40/50/60 px at 100/125/150% (`dpi-*.png`). Place slot i at `handle.x + scaled(i * 40)` so rounding never adds up. The 14 x 3 dash snaps to pixels as today.
- Themes (`themes.png`): Classic, Light (`#9A5200` dash, ink `#14161A`) and Liquid glass (handle filled opaque, as `tab_art::rail` already does for rim themes). The fill alpha is the same in every theme.

## Implementation
- `src/layout.rs` owns the fixed geometry and the hit targets. `src/graphics/tab_art.rs` paints the hover fill and name cross-fade. `src/host/rail.rs` handles motion on the existing clock and matches a press to its release.
- Tests cover two and seven tabs at multiple scales, label widths with the native font, and release on another slot or outside the rail.
- The 96 DPI capture fixture clicks fixed slot centers by index.
