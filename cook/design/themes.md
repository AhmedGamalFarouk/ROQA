# Three new themes: Ember, Moss, Paper

Design handoff, 2026-12-05. Authority: AGENTS.md, `cook/brand/BRAND.md` section 9. Still: `themes/themes.png` (Classic shown for reference; source `batch-dec05-stills.py`).

Surface and ink only. Shape, motion, eyes, icons and copy are unchanged. Accent stays Lamp `#FFB454` on the two dark themes and `#9A5200` on Paper (the Light rule).

| | Ember | Moss | Paper |
|---|---|---|---|
| Idea | warm espresso, a lamp-lit room | deep forest night | warm paper, a softer Light |
| How it differs | brown, not black/navy | green, the only cool-warm neutral | cream, not Light's cool grey |
| Label | `Ember` | `Moss` | `Paper` |
| Key | `ember` | `moss` | `paper` |

## Exact `Palette` values (`src/theme.rs`)
| field | Ember | Moss | Paper |
|---|---|---|---|
| body | `Rgba(23, 17, 13, 1.0)` #17110D | `Rgba(14, 23, 18, 1.0)` #0E1712 | `Rgba(244, 239, 230, 1.0)` #F4EFE6 |
| dock_hover | `Rgba(36, 26, 20, 1.0)` #241A14 | `Rgba(24, 38, 30, 1.0)` #18261E | `Rgba(234, 227, 215, 1.0)` #EAE3D7 |
| ink | `(246, 235, 221)` #F6EBDD | `(228, 241, 232)` #E4F1E8 | `(30, 26, 20)` #1E1A14 |
| accent | `LAMP` | `LAMP` | `LAMP_LIGHT` |
| on_ink | `(23, 17, 13)` | `(14, 23, 18)` | `(255, 255, 255)` |
| glyph | `(230, 214, 194)` | `(194, 220, 203)` | `(74, 66, 54)` |
| tile | `Rgba(59, 44, 34, 1.0)` | `Rgba(42, 61, 50, 1.0)` | `Rgba(216, 207, 191, 1.0)` |
| shadow | 0.9 | 0.9 | 0.5 |
| rim / sheen / high_contrast | None | None | None |

Measured (WCAG): accent on body 10.6 / 10.4 / 5.1; ink 15.9 / 15.7 / 15.1; secondary (0.62) 6.6 / 6.6 / 7.1; tertiary 3.7 / 3.7 / 4.3; glyph on tile 9.4 / 7.9 / 6.4; Paper ink on accent (white) 5.9. All pass the existing theme tests' thresholds.

## Build notes
- `Theme` enum: add `Ember`, `Moss`, `Paper` after `Liquid`; `ALL` grows to 8; `key`, `label`, `palette` arms as above. Order in the combo: Classic, Light, Paper, Midnight, Ember, Moss, Frosted tint, Liquid glass (lights, then solids, then glass) by `ALL` order.
- Paper is a light theme. Add `Theme::is_light(self) -> bool` (`Light | Paper`) and use it instead of `== Theme::Light` at: `theme.rs::palette_with` (deepen), `settings.rs` dark_theme clamp (~l.226), `settings_window.rs` `let dark` (~l.373), `host/command_center.rs` Quick Theme tile on-state and toggle (~l.159, ~l.294: from any light theme go to `dark_theme`, from dark go to `Light`), `backup.rs` (~l.785). `Palette::ink_alpha` / `edge_alpha` already key off dark ink, so Paper lifts faint ink with no change.
- Tests to extend: `theme.rs` tests that list themes by hand (`selected_tab_and_current_date_read_on_their_actual_fills`), `preview/group.rs::hover_uses_each_themes_tile_rgb_and_alpha` (add the three expected hover tiles; compute from `hover(tile, ink)`), `graphics/glyphs.rs` loops over `ALL` pick them up.
- If the owner wants only two, drop Paper: then no `is_light` change is needed (smallest).

## Settings preview
The Appearance page has one Theme combo (`THEME`, `Kind::Combo(170)`). No swatch row: the whole ROQA rebuilds live on pick, which is the preview. Not adding one.
