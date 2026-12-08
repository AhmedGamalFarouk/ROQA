# Dock: return pill

Spec only. Mock: `dock-return-pill.svg` (Classic, Light, Liquid glass; rest, hover, press, drag). No tooltip, no UI Automation, no stored setting.

## 1. What and when
- A small capsule that shows only while the dock is hidden by the Hide button or the Dock shortcut (`dock_away` true, `hidden` false). Gone the moment the dock returns by any path.
- Click: same code path as `tray_show` (host/menus.rs), not a copy. It clears `dock_away` for every monitor, so all pills close together.
- Its own window, per-pixel alpha via `NativeWindow::present`, topmost tool window like `dock_tuck.rs` Strip, no activation (`WS_EX_NOACTIVATE`). Capsule drawn anti-aliased; no window region.
- No timers. It redraws only on input and while a curve runs.

## 2. Size, place
- Pill 48 x 24 DIPs, radius 12. Window = pill + 8 DIPs margin on every side for the theme shadow, drawn inside the same bitmap.
- Hit area is the pill plus 4 DIPs (a 24 DIP target is small; the margin is empty alpha but clickable only to 4).
- First spot: centred on the monitor's work-area edge where the dock was, 8 DIPs in from that edge (bottom dock: bottom centre). Dock on a side: centred on that side. Uses the monitor of the dock surface, never the primary.
- Remembered per monitor in memory for the session (key: monitor device name), forgotten at quit. Not in the store. After a drag, the next hide on that monitor shows it at the dragged spot.
- Kept fully inside the monitor's work area: clamped on drag, on release, and when the work area or DPI changes.

## 3. Glyph (20 px grid, stroke 1.75, round caps and joins, no fill)
- Hide glyph flipped: chevron up, polyline (5.5,12.5) to (10,8) to (14.5,12.5), no ledge. Drawn at 16 px inside the pill, centred. For a top dock flip down, left dock chevron points left in, right dock right: it points the way the dock slides back.
- Ink n7 at rest, n9 (Light: `#14161A`) hover and press. Accent never.

## 4. States
| state | fill | glyph | pill |
|---|---|---|---|
| rest | body (the dock's body colour) | n7, 1.0 | 1.0 |
| hover | body + ink 0.12 | n9, grow 1.08 (pop 360 ms) | 1.0 |
| press | body + ink 0.18 | n9, 0.94 | 1.0 |
| drag | body + ink 0.18 | n9, 1.0 | lift 1.06, shadow one tier deeper |
Fills fade on settle 260 ms. Cursor stays the arrow in every state. Click versus drag: drag starts after 4 DIPs of movement while held; before that, release is a click. Drag tracks the pointer directly (no easing), via mouse capture. Esc or losing capture mid-drag keeps the new spot, no click.

## 5. Motion
- Appear: scale 0.6 to 1.0 plus fade 0 to 1 on pop, 360 ms, from the pill's centre, starting as the dock's slide-out ends. Reduced/fast motion: fade only, settle, times x0.6, no overshoot.
- Disappear (dock back): fade out on settle 260 ms while the dock slides in on slide 240 ms.
- Release outside the work area: slides back inside on slide, 240 ms. Nothing else moves. Frames only while a curve runs.

## 6. Fullscreen and many monitors
- A monitor with a fullscreen app (same `fullscreen` list the dock uses) hides its pill, no animation work. It reappears when fullscreen ends, if `dock_away` is still true.
- One pill per monitor that has a dock surface. Monitors the owner turned off (`off=`) get none. A monitor added while hidden gets a pill at its default spot; a removed one drops its pill and remembered spot.
- Session lock or `hidden` (tray hide-all): no pill; both return with the dock on `tray_show`.

## 7. Themes
All seven, no new colour. The pill uses the dock body and the existing ink tiers, so it reads as a small dock piece.
- Classic, Midnight, Ember, Moss: solid body, shadow as the dock.
- Light (`#ECEEF2`): glyph `#14161A`, shadow 0.55 of the Light tier; check against white windows.
- Frosted tint, Liquid glass: same material as the dock (blur or sheen); the 1.75 stroke must stay legible over bright wallpaper; no rim or hairline.

## 8. Worker notes
- New small module copying the Strip window pattern; geometry in one place (size, margin, default spot, clamp) with unit tests: default spot per dock side, clamp, click-vs-drag threshold, fullscreen hide.
- Glyph: reuse the Hide glyph code with a flip flag, composed with the caller transform (no identity replacement).
- Live check on the second monitor: drag, release outside, click returns the dock, fullscreen video, unplug monitor.
