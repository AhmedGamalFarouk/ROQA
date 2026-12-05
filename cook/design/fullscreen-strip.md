# Full-screen strip

Design handoff, 2026-12-05. Authority: AGENTS.md, `cook/brand/BRAND.md`. Still: `fullscreen-strip/states.png` (source `batch-dec05-stills.py`).

## Change
"Hide in full screen" (a switch today) becomes a three-row combo. The new middle row keeps a slim notch over a full-screen app instead of hiding it.

- Row label: `In full screen` (sub-line `Over a full-screen app`, kept). Rows: `Show`, `Slim strip`, `Hide`. Default `Hide` (today's behaviour).
- Stored: keep `fshide` (bool) and add `fsstrip` (bool, default 0). Show = fshide 0; Slim strip = fshide 1 + fsstrip 1; Hide = fshide 1 + fsstrip 0. Old stores read as before.
- Strip applies to the notch only. The dock stays hidden over full screen exactly as now (a dock strip would sit on a game's taskbar edge).

## What the strip is
- One capsule, 72 x 6 DIP, radius 3, hanging from the top edge at top centre of the full-screen monitor; body fill of the theme, no ears, no shadow, no eyes, no clock.
- Inside: a centred ink dash 20 x 2 DIP at `DISABLED` (0.30) so it is findable on a dark frame and nearly gone on a bright one.
- A timer running: the dash is replaced by the progress fill, accent, inset 2 DIP, full inner width = 100 %. (Progress fill is an allowed accent use.) No other live content.
- Notices: unchanged. Prayer and plain alerts keep the full-screen overlay; others wait as they do today.

## How it expands
1. Pointer rests on the strip for the `reveal_delay` time (`dock_tuck::REVEAL`, Short 90 ms by default): the strip grows into the normal collapsed pill, `pop` (360 ms). Clock and eyes fade in with `settle` over the last 60 %.
2. Pointer stays: the normal hover-open intent opens the panel (or a click in click mode). Nothing new here.
3. Pointer leaves: the panel closes with the existing CLOSE spring to the pill; after `hide_delay` (`dock_tuck::LEAVE`) the pill shrinks back to the strip with `settle` (260 ms).
4. A sweep along the top edge shorter than the reveal delay does nothing.
Frames only while a tween runs; the strip at rest costs nothing.

## Build notes (smallest path)
- `src/settings.rs`: add `fullscreen_strip: bool` next to `hide_fullscreen` (default false), parse key `fsstrip`, write it, extend the default and round-trip tests.
- `src/settings_window.rs`: `FSHIDE` moves from the switch map (`FSHIDE => &mut s.hide_fullscreen`, ~l.522) to the combo rows (beside `NOPEN => &["Hover", "Click"]`, ~l.598): `&["Show", "Slim strip", "Hide"]`; read/write in the row match (~l.1417 / ~l.1542) mapping to the two bools.
- `src/settings_window/routes.rs`: `r(FSHIDE, C, "Hide in full screen", ...)` becomes `r(FSHIDE, Kind::Combo(120), "In full screen", "Over a full-screen app")`.
- `src/host.rs::refresh_fullscreen` and `apply_visibility`: when `fullscreen_strip`, a monitor in `self.fullscreen` keeps its notch surface shown but slim; the dock is hidden as now. The tuck comment "A strip never shows over a full-screen app" stays true for the dock.
- Slim geometry: in `src/layout.rs` add `const SLIM: NotchShape { width: 72, height: 6, radius: 3, ears: 0 }` and a `slim` argument (0 to 1) in `notch_shape_with_notice`, lerping `from` toward `SLIM`. Hit-testing, the drawn body and the window region already share `notch_body`, so they stay in step.
- `Role::Notch` gets one `slim: Tween` (rest 1.0 over full screen, 0.0 otherwise). Hover enter: after the reveal delay (reuse the `intent` deadline pattern in `set_notch_hover`, not a new timer) retarget 0.0 with `motion::POP`/`POP_TIME`; leave: deadline `hide_delay`, then retarget 1.0 with `SETTLE`/`SETTLE_TIME`.
- Clock, eyes and badges multiply their alpha by `1 - slim`; the dash/progress draw at `slim`. Eyes doze timers must not run while slim (no frames).
- `src/host/settings_bridge.rs`: `old.fullscreen_strip != ...` joins the `hide_fullscreen` check that clears `fullscreen_generation`.
- Never the primary monitor: the strip shows on the monitor `fullscreen_monitor` reported, and only if the owner has the notch on there.

## Test
Settings round-trip of the three rows; `notch_shape_with_notice(0.0, _, _)` at slim 1.0 equals SLIM; hover on strip reveals after the reveal delay only; full-screen exit restores the normal pill with no frame left running. Live check on the second monitor with a full-screen video.
