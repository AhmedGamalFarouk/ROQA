# Keep awake: end time, pill mark, "Measuring" meters

Designer spec, 2026-12-14, for Module 11 P3 and P8 (`reports/modules/11-devices-system.md`, owner answers 2 and 4 accepted). Stills: `cook/design/keep-awake/` (Classic and Light, drawn by `render.py`, a stand-in for the D2D drawing; not a live capture). Spacing follows `command-center.md` with `spacing-system.md` (panel 304, pad 8, gutter 8, tiles 140 x 48); nothing here re-plans spacing.

## (a) Keep awake tile in the Command Center

No new control. The tile stays a `QuickTile` and a tap cycles its state, the way Theme and Power mode already cycle on click:

| Tap from | Goes to | State line | Stills |
| --- | --- | --- | --- |
| Off | 1 hour | `Until 3:40 pm` | `02-tile-hour-*` |
| 1 hour | Until I stop | `Until I stop` | `03-tile-until-stop-*` |
| Until I stop | Off | `Off` | `01-tile-off-*` |

- Why a cycle, not hold or a chooser: hold is invisible (no tooltips, no Narrator, so nothing would teach it), a chooser is a new control. The cycle reuses the existing click and the state line says what the next tap gave. Two taps to "until I stop" is fine for a rare choice; one tap gives the safe default.
- The time is the end time, not a countdown: it never changes while shown, so nothing redraws per minute (no timer, priority 1). Written with `prayer_os::clock_label` (the user's 12/24 hour format, "3:40 pm" or "15:40"). A second tap within the hour keeps the screen awake with no gap.
- On (either mode) looks like every other on tile: tile ink 0.18, disc 0.20, glyph 1.0, the 6 px Lamp dot before the state line. The Lamp dot is the existing "selected indicator", not a new accent use. Glyph stays `Glyph::Sun` in ink (today's tile glyph).
- When the hour ends, the tile returns to Off on the next popup draw and the pill mark goes away (settle fade). No notice: the user did nothing, so ROQA says nothing. Quit ends it (as today); lock does not.
- Screen stays on in both modes (owner answer 3).

## (b) Closed-pill mark while on

- `Glyph::Sun`, the same glyph as the tile, so the two read as one thing. 16 DIP, stroke 1.75, ink at 0.62 (secondary text tier), never Lamp: the eyes are Lamp in this same pill, and a second Lamp shape would compete with them. Not a box, ring or hairline.
- Place: centre at body left + 18, vertical middle of the pill (the same `middle` the privacy dots use, so it holds through the close spring). It mirrors the mic dot slot on the right (`05-pill-mark-mic-*`); eyes and clock stay centred and untouched (`04-pill-mark-*`).
- With System readings showing (`06-pill-mark-readings-*`): the mark keeps the same spot and the readings start 18 further right (left inset 16 becomes 34); the measured readings width grows by that 18, so the pill widens rather than squeezing.
- Shows on the plain closed pill and the readings pill only. Media, notice and open notches own their left side; the mark is hidden there (the tile still says it). Full-screen strip: hidden.
- In: fades in on **settle** with the tile change. Out: **settle**. Nothing animates while it is just on.

## (c) System meters: "Measuring" before the first sample

- Today tile (`tab_art.rs` `today_page` meters): when a meter is `None`, draw `Measuring` (caption, ink 0.42, tertiary) at the bar's left instead of the track. Once the first sample comes, the track and fill appear on **settle**. A real 0% keeps today's empty track (a reading, not unknown). Stills `07-meter-measuring-*`.
- The System popup already says `Measuring.`; keep it. The Today word drops the full stop because it sits in a value slot, like `Off` or `Muted`.

## Copy (all 3 words or fewer, no em dash, no exclamation)

New: `Until 3:40 pm` (time from the locale), `Until I stop`, `Measuring`. Kept: `Keep awake`, `Off`.

## Smallest src change (for the implement worker)

1. `src/host/command_center.rs`: `keep_awake: bool` becomes a three-state value (off, until an instant, until stop); `Quick::KeepAwake` press cycles it; tile text from the state. One host deadline at the end instant only while in the 1 hour mode (the notice-end pattern), none otherwise. `system_os::keep_awake` unchanged.
2. Pill mark: one `Glyph::Sun` draw in the closed-pill privacy pass (`tab_art.rs`, next to `draw_privacy`), alpha from a settle fade the scene already carries; a `bool` in `NotchScene`.
3. Readings inset: the sysbar left inset and measured width add 18 DIP while the mark shows (`sysbar` draw, `layout/room.rs` `set_sysbar_width`).
4. Today meters: the `None` branch draws the word instead of the track.
No new glyph, curve, setting, store key, thread or timer beyond the one deadline while on. Expect `host.rs` +0 to a few lines (logic in `command_center.rs`).

## Open

- If the owner later wants a quiet "Keep awake ended" peek, it would be a `Mark::Clock` notice; not proposed.
- Mark hidden under media and notices is a trade: those pills have no free left slot without a layout change.
