# Dock magnify

Design handoff, 2026-12-05. Authority: AGENTS.md, `cook/brand/BRAND.md`. Still: `dock-magnify/magnify.png` (source `batch-dec05-stills.py`).

## Behaviour
Icons near the pointer grow, the one under it most, and follow the pointer smoothly along the bar. The bar, the slots and every hit area keep their size and place.

- Distance `d` = pointer x minus the icon cell centre, in slots (`SLOT_DIPS` 56). Continuous, so the wave glides between icons.
- Scale: `1 + 0.25 * amp * (1 + cos(pi * min(|d| / 2.5, 1))) / 2`. Max 1.25 (40 to 50 DIP) under the pointer; 1.16 one slot away; 1.02 two away; 1.0 beyond 2.5.
- Lift: `ICON_LIFT_DIPS * (scale - 1) / 0.25` (up to the existing 5 DIP). Growth is centred on the icon then lifted: a 50 DIP icon lifted 5 stays inside the 64 DIP bar (top margin 2 DIP), so the dock window never grows.
- No overlap: neighbour sizes (50 + 46.4) / 2 = 48.2 < 56 pitch, so icons never touch.
- `amp` is the dock's existing inside tween (`self.motion`, `SETTLE`, `HOVER_IN_TIME` in / `HOVER_OUT_TIME` out). Entering eases the wave up, leaving eases it down. No new curve, no spring.
- While the pointer moves inside the dock, one frame per `WM_MOUSEMOVE` (no clock); at rest no frames. Drag in progress: `amp` targets 0, so drag gap math is untouched.
- Reduced motion (`motion::calm()`): magnify still follows the pointer (it is not an animation) but enter/leave take `motion::time` (x0.6). Nothing overshoots.
- Running dot, badge: the dot stays fixed at the bar bottom; the badge rides the icon's top-right corner as today.
- Buttons (Start, Quick, widgets) and folders/groups: same rule; they are cells too. Widgets wider than a slot do not scale.

## Setting
Dock page, card "Dock layout", a switch after "Icons at the start": `Magnify icons under the pointer` (no sub-line). Default on. Stored key `dockmag` (1 default). Off: today's hovered-icon grow (10 %) and lift with `pop`, unchanged.

## Build notes
- `src/settings.rs`: `dock_magnify: bool` (default true), key `dockmag`, write it, tests.
- `src/settings_window.rs`: new id `DOCK_MAG`, switch map entry `DOCK_MAG => &mut s.dock_magnify` (beside `DOCK_HIDE`); `routes.rs` row in "Dock layout" and the search list (`vec![DOCKSTYLE, DOCK_LEFT, DOCK_MAG, ...]`).
- `src/host.rs`: `Role::Dock` gains `pointer: Option<f32>` (x in device px, set in the dock's mouse-move path next to `hover_dock`, `None` on leave). `paint_dock` computes each slot's `hover` input as the magnify weight when `settings.dock_magnify`, else the per-slot pop tween as now. Mouse move with magnify on sets `self.live = true` for one frame only.
- `src/graphics.rs::icon_metrics(hover, icon, dpi)`: takes a max grow (0.10 today, 0.25 with magnify) so both modes share it; keep the whole-pixel snap at rest.
- Hit-testing: `dock::slot_at` and `dock::span` are unchanged, by design. Add a test that the largest magnified icon's rect stays inside its `span` cell at 96, 144 and 192 DPI.
