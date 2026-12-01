# Notch redesign (merged, final draft)

Design handoff, 2026-12-01. Design only: no `src/` change until the owner says build. Authority: AGENTS.md, `cook/brand/BRAND.md`.
Mock: `notch-character/final/mock.html` (`#media`, `#timer`, `#pages`, `#dock`, `#themes`); stills `notch-character/final/{media,timer,pages,dock,themes}.png`. Sources merged: Claude draft, Sol 6.2 (`notch-character-sol.md`), Gemini 4 (`notch-character-gemini.md`).

## Owner decisions (2026-12-01)
1. Eyes keep appearing exactly as today.
2. The played time stays on the media pill (the closed pill is unchanged).
3. Timer header: `How long?`.
4. The settings button leaves the notch; a gear goes at the dock's far end.
5. Add the Media opening motion (Sol).
6. Name only the current tab in the rail.
7. Add Gemini's Focus hint and Timer header cue.

## What changes
| # | surface | now | final |
|---|---|---|---|
| 1 | Notch, every page | tune disc in the bottom-right corner (`layout::gear`, `graphics::settings_button`) | removed; the corner is free |
| 2 | Dock | no ROQA Settings button (quick settings sliders is Windows') | cog capsule after the chevron, 44 DIP button, 20 DIP outline glyph, no fill, no tooltip; click opens Settings; app menu keeps Settings and Quit |
| 3 | Media opening | pieces appear when the panel is open | one motion on the open spring: the pill's album tile grows into the cover, played time moves to the left of the seek track, the clock stays at the right edge; close plays it backwards |
| 4 | Media panel | `•••••` under the clock, gear on the volume row | dots removed (also fixes the Liquid glass backing box), no caption, volume track widens into the freed corner |
| 5 | Timer ready | `Pick a time`; presets and modes in one set; `Focus` in accent text | `How long?`; presets (5, 10, 15, 25 min) alone on row one; `Focus`, `Remind`, `Stopwatch` as quieter 22 DIP chips on row two; hint beside them: `Focus runs 25 min work, 5 min rest.` |
| 6 | Timer running | count and bar; header says `Timer` | header right: `Focus · 1 of 4` (only for Focus rounds); Pause is the one accent action; bar is segmented 4:2:4:2:4:2:4:3 for Focus |
| 7 | Timer paused | unspecified | value and bar freeze (bar dimmed), caption `Paused at 12:48`, Resume takes Pause's place, Cancel stays |
| 8 | Prayer | gear on the Isha chip; amber countdown; brown next fill | gear gone, chips full width at 28 DIP; Hijri date in the header's right; countdown in neutral ink; past/current/next by neutral fill (0.07 / 0.14 / 0.20); a 14 x 3 Lamp dash under the next chip (selected indicator) |
| 9 | Weather | gear clips the forecast tile; empty 4th slot with 3 hours | calendar button in the corner; forecast cells share the tile (168 divided by the hour count); footer `Open-Meteo · updated 2 h ago` (the source name stays as the attribution) |
| 10 | Shelf | `Files`/`Copied` switch at 2% contrast, no visible add button | switch 22 DIP with an active fill at 0.20; `+` disc top right (file picker); `Clear` capsule there on a populated Copied; footer capsules 24 DIP |
| 11 | Notice buttons | `Eject`, `Allow`, `Deny` at 14 DIP | 22 DIP capsules (`layout::notice_button`, notice room 8 to 16) |
| 12 | Rail | active tab named; the Lamp bar clips its rounded edge | still only the current tab named; the Lamp indicator becomes a 14 x 3 dash 1.5 DIP above the rail's bottom edge, sliding on `slide` (240 ms) |

Not changed: eyes and moods, the closed media pill, the resting pill, Midnight/Light/Frosted/Liquid (surface and ink only), capsule grammar, the three curves.
Skipped from the drafts: Gemini's track title on the media pill, the `Up next` caption, `Drive ready` copy swaps and other copy rewrites, Sol's all-names rail.

## Copy
| where | now | final |
|---|---|---|
| Timer header | Pick a time | How long? |
| Timer hint | none | Focus runs 25 min work, 5 min rest. |
| Timer round cue | Timer | Focus · 1 of 4 (Focus rounds only; live readout) |
| Timer running | of 25 min | left (next to the count) |
| Timer paused | none | Paused at 12:48 / Resume |
| Weather footer | Weather by Open-Meteo.com | Open-Meteo · updated 2 h ago |
| Media idle | Nothing playing | Nothing playing. |
All new lines: 7 words or fewer, sentence case, no exclamation mark, no em dash, no emoji. The `·` separators are existing notch punctuation.

## Rules kept
Event-driven, no new timer, thread or poll. The opening motion rides the existing open spring and `--fast`. Accent only on: eyes, the one primary action per page, progress fill, selected indicator, the prayer sun. No hairline boxes; the Shelf drop zone stays the one dashed outline.

## Build notes (after approval, smallest first)
1. Dock gear: `src/dock.rs` (`Button::EXTRA` and the tail layout, `BTN_DIPS` 44), `src/graphics/glyphs.rs` (cog glyph, 20 DIP grid, 1.75 stroke), `src/dock_menu.rs` (`Item::Settings` already exists). Needs its own settings switch if the owner wants it hideable. Do this first: it is what lets the notch gear go.
2. Remove the notch gear: `layout::gear`/`gear_at`/`GEAR_SIZE`, `graphics::settings_button`, `host/notch_clicks.rs` hit test, `layout/notice_footer.rs` plate offset; update their tests (`the_gear_sits_clear_of_every_control`, `notices_leave_room_for_the_settings_target`, `prayer_chips_clear_each_other_and_the_tune_hit_area`).
3. Timer, Prayer, Weather, Shelf, rail: `src/graphics/tab_art.rs` (`timer_page`, `timer_bar`, `prayer_page`, `weather_page`, `days_disc`, `shelf_switch`, `shelf_tools`, `rail`), `src/layout.rs` (`prayer_chip`, `days_button`, `shelf_action`, `notice_button`), `src/tabs.rs` copy. Pause and Resume already exist (`timer::View.paused`, `Ctl::Resume`): only the paused look is new.
4. Media opening: `src/graphics/media.rs` (`media_plan`) interpolates the tile, elapsed and clock by `scene.progress`; drop `paint_meter` from the open panel and widen `VOLUME_BAR`.
5. Verify: all themes at 100% and 150% DPI, RTL and long titles, Timer start/pause/resume/cancel, Prayer rollover, exe size delta. Live tests on the second monitor.
