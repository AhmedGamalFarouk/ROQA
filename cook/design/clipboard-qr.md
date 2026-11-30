# Clipboard QR

Design handoff, 2026-11-30. Mode: Operate. Ready for implementation. Authority: AGENTS.md, cook/brand/BRAND.md, checked against the current Shelf Copied list (`src/clipboard.rs`, `host.rs::click_clips`, `host.rs::shelf_menu_at`), the owned menu (`src/dock_menu.rs`) and the moon popup hero (`src/graphics/moon.rs`, `host/menus.rs`). No production code changed.

## What it does

The user copies text. On Shelf > Copied they right-click a clip, pick **Show QR code**, and a card hangs under the notch with that clip as a QR code to scan with a phone. Generated locally, only on that click, from the in-memory clip. Nothing is written to disk, logged or sent anywhere.

## Placement and why

**Entry: right-click a clip capsule on Shelf > Copied → ROQA's own menu with one row, `Show QR code`.**

- The Copied list is where copied text already lives, in memory only. The clip under the pointer is exactly the text the user means, so there is no guessing between "clipboard now" and "an older copy".
- It reuses the existing Shelf right-click path. `shelf_menu_at` today returns early when `shelf.copied` is on; it gains the Copied branch. The Files list already opens a one-row owned menu (`Remove from Shelf`), so a one-row menu is the established pattern.
- It reuses the anchored-interaction contract for free. The menu and the card are `dock_menu::Menu` with `Spec.dock` = the notch HWND that was right-clicked, so `interaction_owners` already holds the notch and tuck while either is open.
- Rejected: a hover QR glyph next to Clear (adds chrome to every clip view for a rare action); the tray menu (no originating surface, the tray is the plain Windows menu); a dock button (no clip context); drawing the code inside the notch panel (140 DIP tall, too small to scan at version 15).

Left-click on a clip keeps its current job (copy back to the clipboard). No hotkey, no setting, no new page.

## The card

A `dock_menu::Menu` opened with `Menu::open` (click-opened, takes the foreground like other ROQA menus), built like the moon popup: a hero row then a plain read-only row.

```
window      258 x 298   (panel + 8 margin each side, existing MARGIN)
panel       250 x 290   radius 23 (shared popover radius), themed body via Graphics::panel
paper tile  238 x 238   at inset 6, radius 17 (23 - 6), fill #FFFFFF in every theme
code        centred in the tile; module = floor(tile_px / (n + 8)) whole device pixels,
            n = 21 + 4 (version - 1); quiet zone is at least 4 modules (the rest of the tile)
modules     #14161A, axis-aligned filled rects, no anti-aliasing on module edges
caption     34 DIP row under a 6 DIP gap: the clip's one-line preview (clipboard::preview),
            Segoe UI Variable Text 12/400, ink alpha 0.6, leading, 16 DIP side inset,
            trailing ellipsis, one line
heights     6 + 238 + 6 (hero = 250) + 34 + 6 = 290  ->  QR_HERO = 250 - 34 = 216 extra over one row
```

- Position: horizontally centred on the notch window's centre, top edge 8 DIP below the **collapsed** pill (notch bounds.y + 30 + 8 DIP at the notch DPI), clamped with `dock_menu::place_below` to the work area of the notch's own monitor. Compute from the collapsed shape (progress 0), not the live motion value: the panel closes when the menu opens (existing `set_notch_hover(false)`), so the expanded bottom would leave a gap.
- Module sizes at the extremes (100% DPI): version 2 (25 modules) 7 px; version 4 (33) 5 px; version 15 (77) 2 px. At 125/150/200% the floor gives 3/3/5 px for version 15. Phones read 2 px modules at 10 to 20 cm; that is the floor, never fractional modules.
- No accent anywhere on the card. The QR is content, not a primary action, and Lamp in a code breaks scanners. No hover lift on either row (both are read-only, like `Item::Label`).
- No title, no close button, no Copy button. Esc and clicking away close it.
- Motion: the existing menu reveal (stretch 0.94 to 1, settle) in and out; in-app fast motion applies as it does to every menu. No other animation, no timer.

## Themes

Surface and ink change; the paper tile and modules never do (a scanner needs dark on light, and inverted codes fail on many phone readers).

| theme | panel body | caption ink 0.6 over | paper / modules |
|---|---|---|---|
| Classic | `#000000` | `#FFFFFF` | `#FFFFFF` / `#14161A` |
| Light | `#ECEEF2` | `#14161A` | same |
| Midnight | `#0B1020` | `#E8EEFF` | same |
| Frosted tint | rgba(16,20,32,.74) baked, rim .70/.14 | `#FFFFFF` | same |
| Liquid glass | rgba(16,24,42,.76) with sheen, rim .95/.16 | `#FFFFFF` | same |

High contrast: the panel follows the existing popover rule; the paper stays white and modules stay near-black (that is already maximum contrast). "Match system accent" does not touch the card (no accent used).

## Encoding and limits

- Byte mode, UTF-8 bytes of the clip exactly as stored (not the collapsed preview; line breaks and spaces kept). No ECI header: phone scanners assume UTF-8.
- Error correction **M**, versions **1 to 15**, smallest version that fits, automatic mask (lowest penalty of the 8).
- **Max: 412 UTF-8 bytes** (version 15-M byte capacity). That is up to 399 ASCII characters, about 206 Arabic letters, about 137 CJK characters.
- A clip whose character count equals `clipboard::MAX_CHARS` (400) may have been cut when it was copied. It is treated as too long, never encoded: a code of cut text would silently send the wrong thing. (A copy of exactly 400 characters is also refused; accepted trade-off.)
- Beyond the max: no card. The notice row shows `Too long for a QR code.` through the existing `show_notice` (queued by its existing rules, never replacing an earlier notice).

## States

| state | when | what shows | copy |
|---|---|---|---|
| idle | Copied list has clips | the list as today; right-click a clip shows the one-row menu | menu row `Show QR code` |
| empty clipboard | Copied list is empty, or Copied capture is off | the existing empty Copied page; right-click does nothing (no clip under the pointer, same as today's empty Files list) | existing `Nothing copied yet.` / `Copy some text. It waits here.` |
| too long | > 412 bytes or 400 chars | menu closes, no card, one notice | `Too long for a QR code.` |
| encode failed | encoder returns an error (should not happen inside the limits) | no card, one notice | `Couldn't make a QR code.` |
| shown | encode succeeded | card under the collapsed pill | caption = clip preview |
| dismissed | Esc; a click anywhere outside the card (menu loses the foreground); a click on any ROQA surface; the owning notch hides, is turned off for that monitor, or the monitor goes away; ROQA quits | card closes with the reveal out; matrix and caption string dropped with the `Menu` | none |

Clicking inside the card does nothing and keeps it open (the user is aiming a phone). A new copy arriving while the card is open does not change it; the card shows the clip it was opened for. Removing that clip or Clear is not reachable while the card holds the foreground; if the Copied list changes by any path, the card still only shows its own copy and is dropped on dismissal.

## Anchored interaction rules

- Both the one-row menu and the card are `dock_menu::Menu` with `Spec.dock` = the right-clicked notch HWND. There is no ownerless path: the card is opened only from the menu event handler, which has `menu.dock()`.
- Opening the card replaces the closing menu in `self.menu` synchronously (menu closes, card opens in the same handler), so ownership in `interaction_owners` never lapses between them and the notch does not tuck in between.
- While the card is open, the notch on that monitor stays out (held, no deadline). On dismissal the normal release delay starts. Full-screen and explicit user hide still win: the card closes when its owner is no longer visible.
- Monitor: the card uses the work area and DPI of its owning notch's monitor, never the primary.

## Privacy and footprint

- Text source is the in-memory `Clips` entry; the card holds a copy only of the preview string and the module matrix (at most 77 x 77 bits). Both drop with the `Menu`. Never saved, never logged (no `eprintln!` of content or length), never in a crash/diagnostics dump, never sent off the machine.
- Generated on the UI thread on click: one encode of at most 412 bytes with 8 mask trials is well under a millisecond; no I/O, no worker, no timer, no cache. Zero work when not shown.

## Encoder: crate vs hand-rolled

Recommendation: **`qrcodegen` crate, pinned `=1.8.0`** (Nayuki, MIT, zero dependencies, single file, reference-tested against ISO/IEC 18004). Use only `QrCode::encode_binary` (or `encode_segments_advanced` with a byte segment, `QrCodeEcc::Medium`, versions 1..=15, mask auto, boost ECL off).

| option | code | est. release exe delta | risk |
|---|---|---|---|
| `qrcodegen =1.8.0` | ~30 lines of glue | +14 to 20 KB (LTO drops unused numeric/alnum/kanji paths) | low: mature, widely used |
| hand-rolled byte/M/v1-15 | ~350 lines + golden-vector tests | +6 to 9 KB | medium: Reed-Solomon blocks, interleave, version/format BCH and mask penalties fail silently ("phone won't scan") |

The 8 to 12 KB saving does not pay for that risk. The implementer reports the real byte delta from `verify.ps1`; if the crate costs more than 25 KB, stop and report before hand-rolling.

## Implement checklist

Read `.agents/skills/rust-best-practices/SKILL.md` first. Smallest complete change; no new window type, setting or abstraction.

1. `Cargo.toml`: add `qrcodegen = "=1.8.0"` with a one-line comment why; update `Cargo.lock` (locked build).
2. `src/clipboard.rs`: `pub fn qr(text: &str) -> Option<QrCode>` (or a plain `Vec<bool>` + side) that refuses `text.chars().count() >= MAX_CHARS` or `text.len() > 412`; unit tests: ASCII 399 fits at v15, 400 chars refused, 413 UTF-8 bytes refused, multi-byte text, line breaks kept, a short known string yields version 1 or 2 and finder patterns at the three corners.
3. `src/dock_menu.rs`: `Item::ShowQr` (label `Show QR code`) and `Item::Qr` hero (label empty); `hero()` adds `QR_HERO` (216 DIP) when the first item is `Item::Qr`; the card carries its matrix in `Spec` (one optional field, like `icons`). No hover/selection on `Qr` or the caption `Label` row.
4. `src/graphics.rs` `paint_list` + a small `graphics/qr.rs` (like `moon.rs`): draw the paper tile (r17) and the modules as filled rects snapped to device pixels, one brush, `D2D1_ANTIALIAS_MODE_ALIASED` for the modules only; caption via the existing row text at 12/400, alpha 0.6, ellipsis.
5. `src/host.rs::shelf_menu_at`: when `shelf.copied`, hit-test the clip slot (existing `layout::shelf_at`, `clips.absolute`), open the one-row menu with `Spec.dock` = that notch HWND and the clip's absolute index; keep the Files branch unchanged.
6. `src/host/menus.rs` menu events: `Item::ShowQr` → look up the clip by index (it may be gone: do nothing), check limits (notice `Too long for a QR code.` or `Couldn't make a QR code.`), else open the card with `Menu::open`, placed per "Position" above, replacing `self.menu` in the same handler. `Item::Qr`/caption clicks are ignored.
7. Dismissal: confirm the existing menu paths (Esc, foreground loss, click on another ROQA window, owner hidden) close the card; add the owner-not-visible close if the menu path lacks it for notch owners.
8. Tests (no live input): limits; one-row menu spec carries the notch HWND; card placement centred under the collapsed pill and clamped on a second-monitor work area; ownership held from menu to card without a gap; card closes when its owner hides.
9. Docs in the same commit: README (Shelf Copied: right-click for a QR code), `graft/src/clipboard.md` and `dock_menu.md` card symbol lists if they become wrong.
10. `scripts\verify.ps1` passes; report the exe byte delta. Live check on the second monitor: scan versions 2, 4 and 15 with a phone at 100% and 150% in Classic and Light.

## Mock stills

Static mocks, not app screenshots. The Copied page drawing is approximate; the spec governs.

- [Flow / Classic](clipboard-qr/classic.png): rest, right-click menu, shown card, too long notice.
- [Flow / Light](clipboard-qr/light.png).
- [Five themes](clipboard-qr/themes.png): the card on each surface; paper tile constant.
- [Sizes](clipboard-qr/sizes.png): versions 2, 4 and 15 in the same 238 tile.
- Source: [mock_stills.py](clipboard-qr/mock_stills.py) (Pillow + the Python `qrcode` package, mock only; not a ROQA dependency).

## Design review

One accent rule kept (none on the card). Capsule grammar: popover r23, paper tile r17 = 23 - 6, rows r17. Voice: `Show QR code` (3 words), `Too long for a QR code.` (6), `Couldn't make a QR code.` (5). No new surface type, timer, setting, tooltip, dependency beyond the encoder, or disk write.
