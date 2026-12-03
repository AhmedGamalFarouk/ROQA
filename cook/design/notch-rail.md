# Notch tab rail: hover moves nothing (design spec, 2026-12-03)

Design only; no `src/` change until the owner approves. Authority: AGENTS.md, `cook/brand/BRAND.md`, `notch-character.md` (owner decision 6: name only the current tab).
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

Only the dash and the cross-fade depend on time. `rail_height` no longer reads hover.
Narrow work areas: the rail uses the body's existing scaling and is never wider than the body's flat bottom.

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

## Build notes (after approval)
- `src/layout.rs`: `rail_width` becomes a constant 40, `RAIL_PAD_X` 0, `RAIL_GAP` 0, and `rail_height` is fixed at 24. `rail_item`, `rail_slot` and `rail_tab_at` drop hover. `Rail.expansion` leaves layout. Remove the slot hit gaps (`half_gap`).
- `src/graphics/tab_art.rs` `items`: draw the hover fill at alpha `.10 * hover`, the glyph at `.55 + .45 * hover`, and the name only for the current slot, cross-fading on its own tween.
- `src/host.rs` `RailFx`: `expansion` becomes hover-only (the current tab is no longer held at 1.0). The name cross-fade reuses one tween per slot. No new clock.
- Tests: replace the hover-width assertions with "hovering any slot moves no slot by a pixel", "press on A, release on B selects nothing", and a 2 and 7 tab bounds check at 96/120/144 DPI.
- In the same commit, update `cook/design/lumabar-redesign.md`, which says hover opens a name.
- `cook/tools/capture-lib.ps1` `Select-Tab` clicks old pixel positions; with fixed 40 DIP slots it can click by index (tool owner).
