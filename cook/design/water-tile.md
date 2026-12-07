# Water tile: a glass that fills

Mode: Operate. Mock stills: `water-tile.svg` (flat, illustrative). **Watch the motion: open `water-fill-preview.html`** (same maths as below, 24 and 96 px, Classic and Light; buttons drink, undo, slow motion). Brand and AGENTS.md rules hold: one clock, three curves, frames only while moving, no tooltips, no particles, no glow.

## Decisions

1. **Outline: adopt Lucide glass-water** (the path in the brief, 24 grid). It replaces `Glyph::Glass` in `glyphs.rs`. Why: taller and wider, so it fills the 20 DIP cell better; rounded base and soft rim fit the capsule grammar; the inner walls are straight, so the fill is one clean shape. The Lucide wave line is not drawn: the live water surface is that line. `Mark::Glass` in `notice_footer.rs` uses the same glyph and changes with it (empty glass, fine). Stroke stays the shared icon stroke (`STROKE`, snapped to whole pixels).
2. **A click on the tile drinks a glass** (same path as the card's "Add a glass": `press_widget(WaterAdd)`; the notch `+1` already calls it, so it animates the tile too). Today a click only keeps the hover card open. Owner decision 2026-12-06: yes, a click adds a glass. Undo stays one move away, in the open card ("Remove one"); no new menu, no toast.
3. **No hop.** The old 3 DIP lift and 8 percent swell on add is removed; the water is the motion. The press dip to 0.92 and the hover swell to 1.10 stay (they are the click feedback).
4. **Water is blue. Owner decision 2026-12-06: water is exempt from the one-accent rule.** The water in the Water glass (dock tile, notice glass, reminder glass) is blue per the table below; Lamp stays the only accent everywhere else (eyes, primary action, progress fill, selected indicator, today marker, prayer sun, muted-mic dot, the Drink capsule). Update AGENTS.md and BRAND.md with this exact sentence. Stroke stays `p.glyph`.
5. Research (web search was thin; this is the standard recipe, tuned for 20 px): two sine layers with different wavelength and opposite travel read as real water; a damped tilt of the whole surface is the slosh; a thin light crest line is the meniscus; a vertical gradient gives depth. Bubbles, particles, foam, glow and rings are out (brand). Cheap in Direct2D: two 13-point polygons, one gradient brush, one stroke, one layer, only while moving.

## Water colours (per theme; contrast of the top colour against the body, graphics need 3:1)

| theme | body | top | bottom | crest | contrast top / bottom |
|---|---|---|---|---|---|
| Classic | `#000000` | `#5BB4FF` | `#2478E0` | `#BFE3FF` | 9.4 / 4.8 |
| Light | `#ECEEF2` | `#2F7FE6` | `#1B5FC4` | `#7DB4FF` | 3.4 / 5.2 |
| Midnight | `#0B1020` | `#5BB4FF` | `#2478E0` | `#BFE3FF` | 8.5 / 4.4 |
| Ember | `#17110D` | `#5BB4FF` | `#2478E0` | `#BFE3FF` | 8.4 / 4.3 |
| Moss | `#0E1712` | `#5BB4FF` | `#2478E0` | `#BFE3FF` | 8.2 / 4.2 |
| Frosted tint | `#131519` (90%) | `#5BB4FF` | `#2478E0` | `#BFE3FF` | 8.2 / 4.2 |
| Liquid glass | `#0E163C` (90%) | `#6CCBFF` | `#2E8CF0` | `#CFEFFF` | 9.7 / 5.1 |

Water is always opaque. Liquid glass uses a lighter sky blue so it separates from its navy body. Store these as one small table keyed by theme (not in `Palette` accent; the accent is unchanged). Stroke `p.glyph` sits over water for half its width: its edge against the surface stays high contrast; accepted.

## Geometry (24 grid, centre-line of the stroke; W = 24 = the glyph side, fractions below are of W)

Outline, rim 3, floor 22, walls and the geometric-mask clip exactly as before (mask = glass outline, fill, pop; the stroke draws over it).

- Shown level `L`: 0 when nothing drunk, else `0.12 + 0.88 * min(n/goal, 1)`. Surface centre `y0 = 20.95 - 15.45 * L`. Shallow scale `sc = min(1, L / 0.3)` multiplies every amplitude and the tilt below.
- Surface point at x: `y = clamp(y0 - A * sin(2*pi*(x - 5.1)/lambda + P) + slope*(x - 12), 3.6, 22.5)`, sampled x = 3 to 21 step 1.5 (13 points), closed down to y = 23. The 3.6 floor keeps water 0.6 under the rim even in a goal splash.
- **Back layer** (draw first): colour `top` at 50% alpha, `lambda_b = 9` (0.375 W). **Front layer**: vertical linear gradient `top` (at its highest point) to `bottom` (at y = 22), `lambda_f = 13` (0.54 W).
- **Crest (meniscus)**: the front surface as an open polyline, `crest` colour, 85% alpha, width `max(0.9 grid, 1 physical px)`, round caps and joins, inside the clip.
- **Wall sheen** (only when the glass is 28 px or larger, so the reminder and notch glass, not the dock tile): a static vertical strip x 7.1 to 8.0, y 6 to 17, white at 20% alpha (Light 35%), clipped to the glass, drawn over water and air. It is the glass wall catching light; nothing else is refracted.

Rest (still picture): front `A_f = 0.030 W` (0.72), `P_f = 0`; back `A_b = 0.018 W` (0.43), `P_b = 1.1 rad`; `slope = 0`.

## Motion (one clock: `Tween`s in `Readings`; no new curve)

Two tweens, as before: `level` and `ripple` (`SETTLE`, now **800 ms**, lengthened from 560 so the slosh can be read; `WATER_RIPPLE_TIME`). Let `w` = the eased ripple value (0 to 1), `env = (1 - w)^2` (reaches exactly 0 at the end: flat, no jump), `b` = boost, `dir` = +1 add, -1 undo.

| quantity | formula during the ripple |
|---|---|
| front amplitude | `(0.030 + 0.075 * b * env) * W * sc` (peak 1.8 grid at b 1) |
| back amplitude | `(0.018 + 0.050 * b * env) * W * sc` |
| front phase | `P_f = dir * 2*pi * 2 * w` (2 whole cycles, travels right on add) |
| back phase | `P_b = 1.1 - dir * 2*pi * 3 * w` (3 whole cycles, the other way: the two layers cross, which reads as water) |
| tilt (slosh) | `slope = dir * 0.16 * min(b, 1.2) * env * sin(2*pi * 2 * w) * sc` (about 1.1 grid at the walls at most; swings left then right, decays) |
| goal brighten | only on the goal add: mix `top` and `bottom` toward white by `0.22 * sin(pi * w)` and `0.13 * sin(pi * w)`, once |

- `level`: add `retarget(L, 360 ms, POP)` (overshoot clamped to 1); undo or any lowering `retarget(L, 260 ms, SETTLE)`.
- Boost `b`: add 1.0; add that **meets the goal** 1.8; add past the goal 0.6; undo 0.5. A new click restarts the ripple from the current level (accepted: reads as another splash). `--fast` is free through `Tween`.
- All of it is a pure function of `(L, w, b, dir)`; nothing is integrated per frame, so a dropped frame cannot make it wrong. The ripple window is the only thing that keeps frames running; at `w = 1` the picture is the rest wave.

## Moments and edge states

- **0 percent**: no water, no crest (outline only). First glass: water enters from the floor to `L = 0.12` with the add ripple. `L < 0.004` draws nothing.
- **Full / goal met**: `L = 1`, `y0 = 5.5`, rest wave, always 3.6 or more under the rim. Goal moment = the 1.8 splash, the one-time brighten and the mascot's existing happy peek. Nothing else.
- **Past goal**: level stays full, `b = 0.6`.
- **Undo**: the level eases down (SETTLE 260 ms), the ripple runs the other way with `b = 0.5` and the same tilt sign flipped; the surface never rises on undo. Undo to 0 sinks the water out through the floor, then nothing is drawn.
- **Hidden, fullscreen, dock off**: not painted; tweens expire unseen. At rest: still picture, no timer.

## Idle cost

At rest the glass is a static picture: no timer, no thread, no frame. The two tweens finish within 800 ms and `Readings::running` reports false; the dock stops painting. A dock that is hidden or off never paints; the tweens just expire. A paint costs two 13-point geometries, one gradient brush, one stroke and one layer, only while moving. Readings that change while nothing shows the dock cost only the retarget.

## States

| state | glass | water |
|---|---|---|
| empty (0) | outline, ink `p.glyph` | none (no wave line either) |
| partial | outline | `L = 0.12 + 0.88 * n/goal`, rest wave |
| full / goal met | outline | `L = 1`, rest wave, top 2.5 under the rim |
| adding | outline, press dip 0.92 then pop back | level rises 360 ms, ripple runs right 800 ms |
| goal-meeting add | as adding | boost 1.8, one-time brighten, mascot peek as today |
| past goal | as adding | level stays full, boost 0.6 |
| undo | outline | level eases down 260 ms, ripple runs left, boost 0.6 |
| hover | swell 1.10 (unchanged), the card opens as today | unchanged |
| hidden, fullscreen, dock off | not painted | tweens expire unseen |
| Light theme | stroke ink as now | `#2F7FE6` to `#1B5FC4` |

The reading text (`n/goal`) keeps its slide; the card keeps its pips, line of voice and rows; the hover card stays open and refreshes on a click.

## Files an implementer touches

`glyphs.rs` (`Glyph::Glass` path, `glass_fill` rewrite), `graphics.rs` (Water branch, remove the hop block), `graphics/readings.rs` (`hop` becomes `level` and `ripple`, `replace`, `running`), the dock tile click in `host/` (a left-click on `Button::Water` calls `press_widget(WaterAdd)`, once per click, on release like other tiles). `water.rs`, the store, the card and the notch `+1` are unchanged. Update the Water tile tests in `graphics/card.rs` if they assume the old fill.

## Acceptance

- Empty, partial, full and over-goal glasses match the mock at 100, 125 and 150 percent DPI; the fill never leaks past the stroke.
- A click, the card's "Add a glass" and the notch `+1` all raise the water with the same animation; "Remove one" eases it down.
- No frames after about 800 ms (check with the idle frame count); no new timer or thread.
- Seven themes: water uses the table above; the owner watches `water-fill-preview.html` first and the live tile must match its motion.
- Implementer reads `.agents/skills/rust-best-practices`; `scripts\verify.ps1` passes; report the exe byte delta. Live check on the second monitor.

The reminder notice is specified in `water-reminder.md` (same glass, same animation; build together).

Design-only delivery: no source edits. Exe delta 0 B. Updated 2026-12-06 after owner feedback (stale fill, water must be blue).
