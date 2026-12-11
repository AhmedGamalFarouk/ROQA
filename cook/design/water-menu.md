# Water card: a glass you can see

Mode: Operate. Stills (flat, illustrative, 1x DIP): `water-menu/water-menu.svg` (Classic empty, 3 of 8, goal; Light 3 of 8) and `water-menu/water-menu-themes.svg` (Liquid glass, Light at goal). Companion to `water-tile.md` (same glass, same water, same ripple) and `water-reminder.md`. AGENTS.md and BRAND.md hold: three curves in `src/motion.rs`, no tooltips, particles or glow, frames only while moving.

## Idea

Today the card is a header, a row of pips, a line and two buttons. The new card leads with the live glass (the dock tile's glass at 68 DIP), with the count beside it. One big Lamp button adds a glass; a quiet round button undoes one. Everything is the existing card block grammar (304 wide, content 252, 26 in), only taller and with one new block.

## Rows (top to bottom, DIP; card panel 304 x 238, was 184)

| # | Row | Item | Height | Content |
|---|---|---|---|---|
| 0 | top pad | | 18 | |
| 1 | Head | `Item::Head` (unchanged) | 30 | "Water" 15/600 left; right caption "250 ml" 12/400 secondary (the glass size, `water_cfg[1]`). It no longer carries the count or "Goal reached." |
| 2 | Hero | new `Item::Glass(drank, goal)`, inert | 92 | see below |
| 3 | Note | `Item::Note` (unchanged) | 26 | voice line, strings unchanged |
| 4 | Buttons | `Widget(WaterAdd)` + `Widget(WaterRemove)` | 8 gap + 44 | see below |
| 5 | bottom pad | | 20 | |

Total 18 + 30 + 92 + 26 + 52 + 20 = 238.

### Hero (92 high, 252 wide)

- **Glass**: 68 x 68 at (0, 12) in the block. `Glyph::Glass` with `glass_fill` (level, ripple, wall sheen on, since it is 28 DIP or more), exactly the tile and reminder code; stroke `p.glyph`, the shared 1.75 stroke snapped to whole pixels. Not in a tile or circle.
- **Right column**, x = 84 to 252 (168 wide):
  - Count: y 8 to 46, Display 34/600 tabular, primary ink, the number drunk (`drank`, capped 99 like the tile). Beside it on the same baseline: "of 8 glasses" 12/400 secondary ("of 1 glass" when the goal is 1). Gap 8 after the number.
  - Progress: y 56, 8 high, capsules (radius 4). Goal 12 or fewer: one capsule per glass, gap 4, width `min(22, (168 - 4 (goal - 1)) / goal)`; a drunk glass is filled with the water `top` blue of the theme (not Lamp); the next glass to fill is the faint ladder tone at 0.28; the rest 0.16 (the existing off-ladder values, same comment). More than 12: one 8-high capsule track (selected 0.18) with a blue fill of `drank / goal`.
  - Next reminder: y 72 to 88, 10.5/500 secondary, "Next at 3:30 pm". Shown only when the water reminder setting is on, a due time exists (`water_due`) and the goal is not met; otherwise the line is blank and nothing moves. Time in the user's clock format, today's or tomorrow's first slot.
- The hero is read-only: no hover, no click (the glass is not a button; the tile is the shortcut).

### Buttons (block 52: 8 gap, 44 high)

- **Add**: `WaterAdd`, left, fills the row less the undo (252 - 44 - 8 = 200; 252 alone when undo is hidden). 44 high, radius 22, Lamp fill (Light `#9A5200`), ink `#14161A` (Light `#FFFFFF`), label 13/600. Fill alpha 0.92 at rest, 1.0 on hover (existing). Press dip: the whole button scales 0.97 for 90 ms then back (`pop`), as other buttons do.
- **Undo**: `WaterRemove`, right, round 44 x 44, raised ladder fill (hover 0.12), a 12 x 2 minus in secondary ink (hover: primary). Quiet by design: no Lamp, no label, no tooltip. Hidden when nothing is drunk (Add takes the full width; the row stays 44 high so nothing else moves).
- Only Add is Lamp in the card. The glass, the count fill and the pips carry the blue.

## States

| State | Count | Glass water | Progress | Note | Add | Undo | Next line |
|---|---|---|---|---|---|---|---|
| Empty (0) | "0" | none, no wave; outline and wall sheen only | all faint, first at 0.28 | "Start with a fresh glass." | "Add a glass" | hidden | shown if reminders on |
| Partial | "3" | `L = 0.12 + 0.88 n/goal`, rest wave | blue to n | one of the four existing lines | "Add a glass" | shown | shown if reminders on |
| One to go | "7" | as partial | blue to 7 | "One more glass for today." | "Add a glass" | shown | shown |
| Goal reached | "8" | `L = 1`, rest wave, 2.5 under the rim | all blue | "Goal reached. Nice work today." | "One more" | shown | hidden (reminders stop) |
| Past goal | "9", "of 8 glasses" | stays full | all blue | goal line | "One more" | shown | hidden |
| Add hover | | | | | fill 1.0 | | |
| Add pressed | | ripple (below) | newly filled glass eases in | | dip 0.97 | | |

Strings (7 words or fewer, no exclamation marks, no em dashes): "Water", "250 ml", "of 8 glasses", "of 1 glass", "Next at 3:30 pm", "Add a glass", "One more", plus the four voice lines in `water_line`. The old "Goal reached." caption and "3 of 8" caption are removed (the hero says it). The undo has no text.

## Colours per theme

Water, glass stroke and wall sheen: the table in `water-tile.md` (`water_colors` in `glyphs.rs`), unchanged: Classic, Midnight, Ember, Moss, Frosted tint `#5BB4FF` / `#2478E0` / crest `#BFE3FF`; Liquid glass `#6CCBFF` / `#2E8CF0` / `#CFEFFF`; Light `#2F7FE6` / `#1B5FC4` / `#7DB4FF`, sheen 0.20 (Light 0.35). Progress fill uses `top`. Everything else comes from the theme ladder, so seven themes change surface and ink only:

| Part | Colour |
|---|---|
| Card surface | the theme's popup surface (as every card) |
| Title, count | text ink primary |
| "of 8 glasses", "250 ml", Next, Note | secondary 0.62 via `text_ink` (settled contrast at least 4.5:1, Frosted tint and Liquid glass included) |
| Pip, unfilled | ink over body at 0.16; next at 0.28 |
| Pip, filled | water `top` (Light `#2F7FE6` is 3.4:1 on `#ECEEF2`, enough for a graphic) |
| Add | Lamp `#FFB454` (Light `#9A5200`), ink `#14161A` (Light `#FFFFFF`) |
| Undo | raised 0.08, hover 0.12, minus secondary then primary |
| High contrast | Add keeps its solid capsule; water falls back to the system highlight like the tile |

## Motion (no new curve, one clock)

The card keeps its own `Tween`s beside its reveal, the same pair as the tile: `level` (add: `POP`, 360 ms; undo: `SETTLE`, 260 ms) and `ripple` (`SETTLE`, 800 ms, `WATER_RIPPLE_TIME`). Maths is exactly `water-tile.md` (a pure function of level, `w`, boost, direction): boost add 1.0, goal-meeting add 1.8 with the one-time brighten, past goal 0.6, undo 0.5, restart on a new click. `--fast` is free through `Tween`.

- **Opening**: the card reveals as today. When the reveal ends the glass runs one gentle ripple at boost 0.6 (800 ms) so it reads alive, then rests. Frames stop at the end.
- **Add** (Add button, tile click or notch +1 all reach the open card, which refreshes): level rises, ripple runs, count crossfades to the new number (`SETTLE`, 260 ms, old out and new in, 5 DIP rise), the newly filled pip fades from faint to blue (`SETTLE`), Note crossfades if its line changes, Add stays pressed-dip only.
- **Goal-meeting add**: boost 1.8 splash, one brighten, the existing mascot happy peek (unchanged). Add's label crossfades to "One more". Nothing else: no ring, no confetti, no glow.
- **Undo**: level eases down, ripple runs the other way (boost 0.5), count and pip step back (`SETTLE`). At 0 the water sinks out through the floor and the undo capsule fades out in 160 ms (`slide`); Add widens to full width with the same `slide`.
- **Reminders**: the Next line is static text, no animation. The card never polls: it reads `water_due` when it refreshes.
- **Idle**: at rest the card is a static picture. No timer, no thread. A hidden or closed card paints nothing; the tweens expire unseen.

## Edge cases

- Goal 1: "of 1 glass", one pip. Goal 30 or more: bar instead of pips, "of 30 glasses". Count 99 cap as the tile.
- Large text, 150 percent DPI: the right column ellipsizes "of N glasses" before touching the card edge; the count is never clipped (34 high box, 168 wide).
- Light theme: water and Lamp use the Light values above; the glass stroke is `p.glyph` (`#14161A`).
- Fullscreen strip or auto-hide: the card follows the existing anchored popup rules; this redesign changes content only, not ownership, anchoring or dismissal.

## What must change in the code (design only, nothing edited here)

- `src/dock_menu.rs`: replace `Item::Pips(u8, u8)` with `Item::Glass(u8, u8)` (inert; its text in `Spec::titles` is the Next line, empty when none); update `Item::label()` (the `""` list), the card tests (`Item::Pips(3, 8)` in `dock_menu.rs` and `dock_menu/card.rs`), and the match at `host/menus.rs` (line ~1327). Add the `level` and `ripple` tweens to the popup state next to `reveal`, restarted when rows refresh with a changed count, and run frames only while either runs (the same path that keeps the Timer ring and number slides alive).
- `src/dock_menu/card.rs`: `height(Item::Glass(..)) = 92` (Pips 46 goes away); `inert` lists `Glass`; in `layout`, a `WaterAdd` button is 44 high instead of `BUTTON` (36) and `split` makes the Water pair `(width - 44 - 8, 44)`; the block grows to 8 + 44 for that row only.
- `src/graphics/card.rs`: new `Item::Glass` branch (glass at 68 DIP via `glyphs::glass`, count, progress capsules in `water_colors().top`, Next line) replacing the `Item::Pips` branch; `Widget` branch gives Add its 44 radius and the undo its secondary minus. `draw` needs the card's level and ripple passed in (today it receives neither), so thread a `(level, Ripple)` for the Glass item like the tile does. `water_colors` becomes `pub(super)` (or a small `water_top(p)`).
- `src/host/dock_widgets.rs` (`Button::Water` rows, ~line 581): rows become Head ("Water", `"{ml} ml"`), `Item::Glass(drank, goal)` with the Next text, Note, Add, Remove (only when `drank > 0`); drop the "Goal reached." and "n of goal" caption. Next text from `water_due` converted to local time, only when `settings.water` and `drank < goal`.
- Unchanged: `water.rs`, the store, `WaterAdd/WaterRemove` handling in `press_widget`, the tile and notice code. Size ceilings: `graphics/card.rs` and `dock_menu.rs` growth is small; check the no-growth files in `verify.ps1`.

## Acceptance

- Empty, partial, one-to-go, goal and past-goal look like the stills at 100, 125 and 150 percent DPI; the water never leaks past the stroke.
- Add (button, tile click, notch +1) all animate the open card the same way; undo eases down; no frames after about 800 ms (idle frame count); no new timer or thread.
- Seven themes: water per `water-tile.md`, Lamp only on Add, settled text contrast at least 4.5:1.
- Second-monitor live check; `scripts\verify.ps1` passes; report the exe byte delta. Implementer reads `.agents/skills/rust-best-practices`.

Design-only delivery: no source edits. Exe delta 0 B.
