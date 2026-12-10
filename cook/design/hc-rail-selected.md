# Rail: selected tab in Windows high contrast

Spec only. Bypass defect from the autoplan (cook/design/ui-standardization-audit.md, task E8): "a selected state that cannot be told apart".

## Evidence (code, not yet seen live)
- At rest the selected tab is marked only by its glyph ink (`src/graphics/tab_art.rs`, rest branch); the Lamp dash is skipped for a collapsed cell.
- In high contrast `Palette::ink_alpha` returns 1.0 for every alpha above 0 (`src/theme.rs:405`), so the unselected glyphs (tertiary ink) and the selected glyph (`rail_selected_ink`) draw in the same colour. No other cue is left.

## Change
- High contrast only, selected tab at rest: use the grammar the open cell already uses there: fill the cell capsule solid ink and draw the glyph in the body colour (`on_ink`). Every other theme is unchanged.
- No new colour, curve, timer or size. The fill follows the existing reveal so it appears with the rail.

## States
- Hover or open cell: unchanged (already solid ink with flipped glyph).
- Unselected tabs: unchanged.
- Other themes: unchanged; the selected glyph stays marked by ink alone.

## Done when
`scripts\verify.ps1` passes, and a still in Windows high contrast (by hand, test monitor) shows the selected tab as a solid capsule. Until that still exists the report says "not seen live".
