# Eyes: moments

Design handoff, 2026-12-01. Authority: BRAND.md section 5, `src/eyes.rs`. Poses are factors on the 9.5 x 18 capsule.

## What the eyes already do (`src/eyes.rs`)
- Hidden at rest; idle shows every 40 to 100 s: blink, look around, smile (`BLINK`, `LOOK`, `SMILE`).
- Hover: `HELLO` pop in, or `BUMP` squash if already shown. Doze after 20 s with a still pointer; the next move plays `WAKE` (wave).
- Moods: `Happy` (music playing, agent done), `Sleepy` (10 min idle, or 23:00 to 04:59), `Surprised` (any notice: timer finished, power, device, agent needs you), `Adhan`, `Rain`, `Busy` (agent working).
- Lean: +7 while a timer runs, -8 while media plays.
So long idle is already `Sleepy` (half-lidded). A finished timer and a low battery both land on `Surprised`; that is the gap.

## Three moments to add (each is missing today)
| moment | trigger | shape and motion | notes |
|---|---|---|---|
| Sleepy blink | `Sleepy` and an idle show is due | a slow blink: close 160 ms, hold 120 ms, open 260 ms (`settle`), then fade out | Replaces the plain blink only while `Sleepy`. No "z". |
| Happy squint | a timer or Pomodoro round finishes | `Happy` base (1.3 x 0.72, dy -2.6, bottom lid 0.4), `SMILE` steps once | Today a finished timer shows `Surprised`; give it `Happy` and keep `Surprised` for power and device peeks. Pill copy stays `Round done. Rest a little.` |
| Wince | the power notice for low or critical battery | new `Wince`: w x1.2, h x0.35, dy +1, no lids, one `EVENT`-style show | Only for `Low` and `Critical`; charging keeps `Surprised`. |
Accent colour only; no glow, particles or text. Reduced motion: shapes cross-fade in 120 ms.

## Build notes
- `src/eyes.rs`: add `Mood::Wince`, `Facts.timer_done` and `Facts.low` ranked ahead of `alert` in `mood()`, a `SLOW_BLINK` table picked in `tick` when the mood is `Sleepy`, an `eye()` row for `Wince`. Keep `every_eye_fits_the_30_dip_pill_lane` passing.
- `src/host.rs::refresh_eyes` already builds `Facts` from `self.timers.finished()` and `self.power.text()`; add the two facts from `timers` and `power::Raw::low`.
- No new timer or thread: moods change only on existing events, and frames run only during a show.
