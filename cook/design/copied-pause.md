# Copied: Pause beside Clear

Design handoff, 2026-12-14, for module 07 proposals 1 to 3 (`reports/modules/07-copied-text.md` §6, owner answers auto-accepted: Pause is plain on/off, Clear leaves the Windows clipboard alone and says so, Pause visible where copies show, no accent, clips kept whole up to 16,384 with a quiet notice when cut).
Authority: AGENTS.md, `cook/brand/BRAND.md`, `cook/design/spacing-system.md` (not re-planned here). Same header as `shelf-batch-drag.md`; nothing there moves.

Stills: `cook/design/copied-pause/*.png`, drawn by `render.py` there (Pillow, static, sample clips; reuses the Shelf mock kit). Layout and copy mocks, not live captures.

| state | Classic | Light |
|---|---|---|
| Empty | `01-empty-classic.png` | `01-empty-light.png` |
| Populated | `02-populated-classic.png` | `02-populated-light.png` |
| Paused, empty | `03-paused-empty-classic.png` | `03-paused-empty-light.png` |
| Paused, populated | `04-paused-populated-classic.png` | `04-paused-populated-light.png` |

## The capsule

| | |
|---|---|
| Place | `(PAD + 264, 8, 64, 22)`: the header's right corner, exactly where Clear is today. Pause never moves, in any Copied state. |
| Clear | Moves one slot left to `(PAD + 192, 8, 64, 22)`, 8 from Pause. Shown only when the list has clips, as today. |
| Room | Files \| Copied ends at 124. Next header item starts at 208 (populated) or 280 (empty): 84 or 156 DIP clear. Nothing crowds the switch. |
| Look, on | `Pause`, caption 10.5/400, STRONG ink, HOVER 0.12 fill: the same as Clear, so the two read as a pair. |
| Look, paused | `Resume`, full ink, SELECTED 0.18 fill (the ladder's held state, like the switch's selected half). **Never Lamp**: pausing is not the page's primary action. |
| Width | One 64 for both labels ("Resume" is 37 DIP, 13.5 each side), so toggling never shifts it. |
| Hit | The capsule, like `clear_button_at`. |
| Press | Flips `settings.clipboard`, saved through the existing settings bridge, the same flag and save as the Settings switch. No notice: the label and the line below say it. |
| Files view | No change: the add disc keeps `(PAD + 304, 7, 24, 24)`. Pause is Copied only. |

Why the corner and not "next to Clear on its left": Pause is always there, Clear comes and goes. The steady control takes the steady spot, so nothing jumps under the pointer when the first copy lands.

## Paused look

- **Empty** (`03`): the soft tile keeps its glyph and layout. Title `Copying paused.` (LABEL 13/600, STRONG), line `New copies stay out.` (CAPTION, SECONDARY). Unpaused empty is unchanged: `Nothing copied yet.` / `Copy some text. It waits here.`
- **Populated** (`04`): clips keep full ink. They still copy back on click, so dimming them would lie. One line, `Paused. New copies stay out.`, CAPTION 10.5/400, SECONDARY 0.62, right-aligned on the 344 margin of the action row (88 to 112), vertically centred. 135 DIP: it starts at 209, clear of Next (16 to 96) and Undo (116 to 164).
- No dot, no icon, no outline, no tint on the notch or rail. Paused is a quiet fact, not an alert.

Motion: label, fill and line change with `settle` (260 ms cross-fade); press uses `pop` like every chip. No new clock. Fast motion x0.6.

## Cut clips

**No mark.** A clip over 16,384 units is rare, and its capsule already ends in an ellipsis like every long clip, so a mark would sit on capsules that look the same anyway. The click tells the truth when it matters: `Only the start was kept.` (5 words, 109 DIP at 10.5, through `show_notice`). If live use shows people surprised, the fallback is a SECONDARY-ink `Cut` word after the text inside the capsule, never Lamp, never a box.

## All copy

| where | copy | words |
|---|---|---|
| capsule, on | `Pause` | 1 |
| capsule, paused | `Resume` | 1 |
| empty tile, paused | `Copying paused.` / `New copies stay out.` | 2 / 4 |
| list line, paused | `Paused. New copies stay out.` | 5 |
| notice after Clear | `Cleared here. Windows keeps its own.` | 6 |
| notice on a cut clip's click | `Only the start was kept.` | 5 |

All end with a period except the capsule labels (controls). No exclamation, no em dash, sentence case.

## Build notes (implement worker, no redesign)

- `src/layout.rs`: `clear_button` x `PAD + 264` to `PAD + 192`; add `pause_button` at `PAD + 264` and `pause_button_at` beside `clear_button_at`. A no-overlap test for switch, Clear and Pause. layout.rs has a no-growth ceiling: say so if it needs a raise.
- `src/graphics/tab_art.rs`: `shelf_tools` draws Pause/Resume on Copied whether or not the list is empty; `copied_page` draws it on the empty branch too and picks the paused tile copy; the paused line on the action row. The scene needs one `paused` bool.
- `src/host.rs` `click_clips`: Pause hit flips `settings.clipboard` and saves through the bridge (no new option). Clear queues the Clear notice through `show_notice`.
- Only change the README if it describes the Copied header.

## Open questions (recommendation first)

1. **Pause in the corner, Clear moves left?** Recommend yes (above). Fallback: Pause left of Clear, accepting a jump when the first clip lands.
2. **Cut mark?** Recommend none; notice on click only.
3. **Notice on pressing Pause?** Recommend none; the capsule and line change in place.
4. Live check on the second monitor with `run-capture.ps1` (Classic, Light, glass) after the build. Everything here is UNVERIFIED until then.
