# Unified dock previews

Every opened app's hover preview uses the same framed ROQA panel (`preview/group.rs::Panel`). One window, a few windows or many windows (File Explorer is the common case) all get the same frame, title and close. The bare, frameless single-window DWM popup goes away. This replaces the single-window rules in `grouped-dock-previews.md`. Everything else in that spec stays: the 400 ms hover, the 250 ms leave grace, press/release matching, close lifetime, window order, overflow and placement fallbacks.

![Five themes: 1, 3 and 8 windows](unified-dock-previews/themes.png)
![Geometry, Classic, DIP 1:1](unified-dock-previews/geometry.png)

Mock source: `unified-dock-previews/mock.html` (render notes are in its header). The window contents are schematic.

## What changes

1. **One window opens in the panel too.** `Popup::show` always builds `group::Panel`. `Layout::strip` takes `1..=3`, and a count of 1 uses the hero tile below. If the thumbnail fails or the hero does not fit, the window falls back to a one-row list (288 × 52, a capsule), exactly as a failed group does today. `View::Single`, `Single`, `popup_bounds`, `MAX_DIPS`, `CloseButton::place` and the `bounds` helper become dead code: delete them, along with the `popup_bounds` test. Add one `Layout::strip(at, 1)` geometry test.
2. **Theme surfaces keep their alpha.** `Panel::repaint` currently passes COLORREFs into `GdiBatch`, and `bgr()` forces `a = 1.0`. The result: Frosted and Liquid get an opaque body, and their tiles (white at .16) draw as solid white. Body, tile, hover and disabled ink must draw with their palette alpha (premultiplied, which `present` already supports). The smallest fix is an alpha argument on the batch fill path. A separate `round` that takes `Rgba` is also acceptable.
3. **Hover comes from the tile, not the body.** Hover = `tile` mixed 12% toward `ink`, with alpha `tile.a + 0.08` (capped at 1). Disabled chevron = `ink` at alpha .36 over its control. This replaces `tint(body, ink, 14/36)`.

## Geometry (DIP; convert once per DPI with `dock::px`)

| mode | when | panel | tile / row | inside |
|---|---|---|---|---|
| Hero | 1 window, thumbnail OK, fits above | 272 × 196, r20, pad 8 | 256 × 180, r12 | well 150, title band 30; image inside the well inset 8, at most 240 × 134 |
| Strip | 2 to 3 windows, all thumbnails OK, fits above | 376 / 560 × 152, r20, pad 8, gap 8 | 176 × 136, r12 | well 106, title band 30; image at most 160 × 90 |
| List | 4+ windows, or any failure or no room above | 288 wide, rows × 36 + 16 high, **r26**, pad 8 | row 36 high, capsule r18 | title inset **14**; close 32 at the row's right, centred vertically; overflow rail 32 at right (6 rows max) |

- Radii follow the brand's parent-minus-inset rule: hero/strip panel 20 = tile 12 + 8; list panel 26 = row 18 + 8. A one-row list (52 high) is therefore a true capsule. Today the list panel uses 20; change it to 26.
- Image: contain, centred, never upscaled, never cropped (the existing `within`). 16:9 hero → 238 × 134.
- Title: Segoe UI Variable Text 12/400, `ink`, one line with an ellipsis, centred vertically in its 30 band (strip/hero) or its row. Fallback: window title, then app name, then `Window`. Hero/strip title inset 8; list rows 14, so the text clears the capsule curve.
- Close: 32 circle, 20/32 `Glyph::Close`, stroke 1.75. Hero/strip: a separate overlay inset 4 from the well's top-right. List: drawn in the panel, at the row's right with an inset of 2.
- Placement is unchanged: 8 above the dock, centred on the slot, clamped to the origin's work area. Order: hero/strip above → list above → list below → none. Never cross monitors.

## Colour per theme (sRGB, alpha)

| theme | panel body | tile | tile hover | ink | close at rest (disc / glyph) | close hover |
|---|---|---|---|---|---|---|
| Classic | `#000000` 1 | `#3A3A40` 1 | `#525257` 1 | `#FFFFFF` | `#000000` / ink | ink / `#000000` |
| Light | `#ECEEF2` 1 | `#C6CAD1` 1 | `#B1B4BB` 1 | `#14161A` | `#ECEEF2` / ink | ink / `#FFFFFF` |
| Midnight | `#0B1020` 1 | `#283254` 1 | `#3F4969` 1 | `#E8EEFF` | `#0B1020` / ink | ink / `#0B1020` |
| Frosted | `rgb(19,21,25)` .74 | `#FFFFFF` .16 | `#FFFFFF` .24 | `#FFFFFF` | thumbnail: body RGB opaque; list: body .74 | ink / on_ink |
| Liquid glass | sheen: top `rgb(18,26,62)` .78 → bottom `rgb(12,18,44)` .74 | `#FFFFFF` .16 | `#FFFFFF` .24 | `#FFFFFF` | as Frosted | ink / on_ink |

- Glass rim on the panel, matching the dock: a 1 DIP inner stroke, white, vertical fade from `rim.0` at the top to `rim.1` at the bottom (Frosted .70/.14, Liquid .95/.16). Liquid uses the sheen gradient as its body. Skip the specular blob at this size. Opaque themes get no rim and no outline.
- The close over a thumbnail stays an opaque disc: it sits on unknown window content and needs contrast there. That matches `close_button.rs` today.
- No accent anywhere. Window previews have no primary action, selection or progress. The dock's running indicator stays as it is.

## States
- Rest, hover (tile or row fill), close hover (ink disc, on_ink glyph), chevron enabled (ink) or disabled (ink .36). No pressed fill and no animation. The panel appears ready-laid-out, as today.
- A closed window's tile or row becomes an empty, non-interactive space. Survivors keep their place. The panel dismisses when none remain. A hero whose window closes dismisses at once.

## Checks for the implement worker
- Five themes on the second monitor: one, three and eight Explorer windows. On Frosted and Liquid, the desktop must show through the body, and tiles must read as a light veil, not solid white.
- One window: click the picture to activate, click close to close, and confirm the leave grace still holds the panel. Force a DWM failure to check the one-row capsule list.
- At 150% DPI, the hero must stay 272 × 196 DIP (408 × 294 px). On a short work area, the hero must fall back to the list.

Out of scope, noted only: the list's scroll arrows are text glyphs (`⌃` `⌄`). The mock draws stroke chevrons that match the icon style. Swapping in `Glyph::Chevron` is a follow-up if the owner wants it.
