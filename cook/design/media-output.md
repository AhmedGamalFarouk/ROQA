# Output line in the media panel

Status: built 2026-12-15 (the list is the dock Volume popup's device rows at its own 320 width; it closes 180 ms after the pointer leaves the notch and the list; the name swaps without a cross-fade). Designer: Opus 5.5 worker, 2026-12-15.
Source: `reports/modules/10-media-calls.md` P4, auto-accepted: one quiet line naming where sound plays; click opens the existing output rows; no second selector; ink secondary, never Lamp; hide with one output.
Grid: `cook/design/spacing-system.md` (as is, not re-planned). Stills: `cook/design/media-output/` (`states-classic.png`, `states-light.png`, `popup.png`, `redline.png`), from `cook/design/notch-extras-mocks.py`; drawn from `layout.rs` and `media.rs` numbers, not captured.

## Where it goes and why

The playing panel (360 x 128) has no free row: cover 16..96 x 24..104, transport 84..112, mute 244 and volume 272..344 at 88..108, and the player and mode chips already reach 124 with two players. A line squeezed into the volume column would be 100 wide (about 14 characters) and collide with shuffle/repeat. So the panel grows one row, only while there are two or more outputs.

| Part | Value (DIPs from the body's top-left) |
|---|---|
| Panel height | 128 today; **152** with the line (+24, one 8 gap + 16 row; bottom stays 16) |
| Line row | y 120 to 136 (8 under the band's end at 112), text mid 128 |
| Text | x 108 (`MEDIA_COLUMN`, the title's edge), caption 10.5/400, ink 0.62 (secondary) |
| Chevron | 10 grid, 4 after the text, same ink: says "this opens a list" (the Weather header uses the same cue) |
| Lane | 108 to 344 with one player; 108 to 264 with two players (shuffle and repeat move to the row's end) |
| Long names | the device's friendly name, cut with DirectWrite's trailing ellipsis at the lane end (minus the chevron's 14) |
| Hit and hover | capsule x 100 to text end + 22, y 116 to 140 (24 high, radius 12); hover fill ink 0.12, press 0.24, text and chevron ink 1.0 |
| Two players | shuffle and repeat go from (244, 110) to x 272 and 310, y 121 to 135 (34 x 14, centred on the line); player chips under the cover unchanged (16, 108) |
| Bottom corner | the line's left end (100) is past the 40 radius (the curve spans x 0 to 40), so the row sits on the flat bottom; bottom inset 16 |

Colour: secondary ink at rest, primary on hover. Never Lamp (it is not the primary action, not a selected indicator). Light theme uses the same tiers on `#ECEEF2`.

Words: the device name only, no "Playing on" prefix. `Laptop speakers` (76), `Jabra Evolve2 65` (76), `Headphones (WH-1000XM5)` (132). No period (a readout, not a sentence).

## States (see `states-*.png`)

1. **One output** (or none): no line, panel stays 128, nothing changes from today.
2. **Two or more outputs, rest:** the line in secondary ink.
3. **Hover:** raised capsule, ink 1.0. Pointer cursor as on other notch controls.
4. **Long name:** ellipsis at the lane end, chevron kept.
5. **Two players:** line lane ends at 264; shuffle and repeat on the same row at 272 to 344.
6. **Two players, one output:** as today (mode chips at 110).
7. **Output changes** (user picked a row, or Windows moved sound): the text swaps with a 260 ms `settle` cross-fade on the next frame; no extra motion. The "Sound now on X" peek (module 10 P2) is separate and unchanged.
8. **Panel opening/closing:** the row is inside the body clip, so it reveals with the panel like the controls (`motion::reveal`), no own animation.
9. **Nothing playing / idle Media page:** no line (the idle page is the clock; outputs are in the dock Volume popup).

## Click: the output list (`popup.png`)

Opens the **same rows** the dock Volume popup shows for devices (`Item::Device`, `audio::Device`, `choose_device`), and only those: the master and app rows are left out, because the panel already has the master level and the user clicked a device name.
- Placement: a list popover per `spacing-system.md` (width 256, pad 8, rows 36, radius 26), its left edge on the capsule's left (x 100), 8 under the rail's bottom, clamped to the notch's monitor work area. The notch is its owner (`anchored::Owner(notch hwnd)`), established before it opens, released on dismiss, so the notch stays open while it shows (AGENTS anchored rules).
- Current device: the existing selected dot (Lamp, the "selected indicator" use). Click a row: `choose_device`, the popup closes, the line updates.
- Dismiss: click outside, Esc (the popup's own), or the notch closing.

## Implementation

| File | Change |
|---|---|
| `src/layout.rs` | `OUTPUT_ROW: (f32,f32,f32,f32) = (MEDIA_COLUMN - 8.0, 116.0, 244.0, 24.0)` hit box, `pub fn output_at(..)` like `media_cover_at`; a `MEDIA_OUTPUT_ROOM: f32 = 24.0` added to the media panel's height while an `AtomicBool OUTPUT_SHOWN` is set (same pattern as `PAGE_HEIGHT`/`NOTICE_SHOWN` in `tall`); `mode_chip` returns the row-end place when it is set; `MEDIA_NOTICE_ROOM`, `POWER_NOTICE[1]` and the lyric band offset measured from the grown height. Tests: grown height 152, mode chips move, hit box. **Ceiling: `layout.rs` is at its 2,773-line ceiling; this needs about +35 lines. Raise the ceiling in `scripts/verify.ps1` to 2,810 (owner allows a raise for a feature; say so in the report).** |
| `src/graphics/media.rs` | one `Line` for the name (caption, secondary, trimmed) plus the chevron glyph and the hover capsule; the lyric band's `NOTCH_EXPANDED.height + 16.0` becomes the grown height + 16. |
| `src/host/levels.rs` | `show_levels_popup` is dock-only (`dock_at(hwnd)`): add a notch entry that builds `Levels` with only `devices` (a `devices_only` bool, `rows` skips master and apps), anchored to the notch per `anchored::Owner`. |
| `src/host/notch_clicks.rs` | a click on `output_at` opens it; hover state for the capsule beside the existing control hovers. |
| `src/host/interactions.rs` | the notch-owned levels popup joins `interaction_owners` (holds the notch open). |
| Scene feed (`host.rs`, where `scene.volume` is set) | pass the current device name when `audio.devices().len() > 1`, else none. Read on the existing device-change event, never polled. Expect +3 to +6 lines in `host.rs` (ceiling 5,133; check headroom, raise by the same rule if needed). |
| `src/layout.rs::NOTCH_WINDOW` | check the window height (288) still holds 152 + notice 28 + ask + lyric band + rail + open overshoot; raise to 312 if a test shows clipping. |

Size: about +2 KB (report estimate). Performance: no new work at idle; one name read per device event.

## Live check (second monitor)

Hover and click the line; pick another output; unplug headphones while open; two players; lyrics on; a notice while the line shows; Light and Classic.

## Owner decisions (recommendation first)

1. **Only the output rows in the popup** (recommended): the panel already has the master level. Alternative: the whole Volume popup (master, apps, outputs), zero new row logic but a longer list.
2. **Panel grows 24 only with 2+ outputs** (recommended). Alternative: always show the line (the panel then always grows, even for laptop-only users who cannot switch).
