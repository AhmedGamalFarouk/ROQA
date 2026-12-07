# Dock: Hide button and overflow scroll

Spec only. Mock: `dock-hide-scroll.svg` (Classic, Light, Liquid glass; rest, hover, press, overflow). No tooltips, no UI Automation.

## 1. Hide dock button
- Name: `Button::Hide`. Tail set 2 (Windows shortcuts and Settings), `set()` returns 2, so no group gap to its neighbours.
- Always present, no stored setting, no `dbkey` (like Settings and Battery). `Buttons.hide` is set by the host.
- Order in the tail: `... Tray, Settings, Hide, Desktop`. It is the last full button; the show-desktop strip (`STRIP_DIPS` = 44 + PAD) stays the dock's end cap. No new gap: Hide sits `0` DIP after Settings (same set).
- Cell 44 x 44 DIPs (`BTN_DIPS`), hover/press plate is the existing button capsule (radius 22), no new shape.
- Click: same as the Dock shortcut: `dock_away = true`, then `apply_visibility`. No notice, no animation of its own; the dock's normal slide-out (slide curve, 240 ms) runs. Return: tray icon left-click or Ctrl+Alt+D.
- Dock shortcut (Ctrl+Alt+D) becomes on by default (`settings.hotkeys[group 2]` default true). Existing stores that saved it off keep their choice.

## 2. Glyph (20 px grid, stroke 1.75, round caps and joins, no fill)
- Chevron: polyline (5.5,7.5) to (10,12) to (14.5,7.5). Down, toward the screen edge the dock lives on; mirror vertically for a top dock.
- Ledge: line (5.5,15.5) to (14.5,15.5), capsule ends. Reads as "tuck below the edge".
- Rendered at 20 inside the 44 cell, centred. Ink n6 on the dock (n7 hover), like Settings. Accent never: it is never "active".
- Shared grow/lift effect applies to the glyph only (hover grows 1.08 with pop, 360 ms; press 0.94 then pop back), composed with the caller's transform. The plate does not move.

## 3. States
| state | plate | glyph |
|---|---|---|
| rest | none | n6, 1.0 |
| hover | ink 0.12 (hover tier) | n7, grow 1.08 |
| press | ink 0.18 (selected tier) | n7, 0.94 |
| keyboard focus | none (dock has no focus ring) | n/a |
Plate fades in/out on settle 260 ms. Light theme: ink is `#14161A`, same tiers. Frosted tint and Liquid glass: the plate is ink-over-body like every dock button, no extra rim.

## 4. Themes it must survive
All seven. Check contrast of n6 glyph on each body (Light `#ECEEF2` uses ink 0.62 tier, 5+:1), and the 1.75 stroke on Liquid glass sheen. No per-theme colour is added; only the existing ink and tone ladder.

## 5. Overflow scroll (many pins)
- Trigger: only when the app slots are wider than the room between the lead buttons and the tail. Otherwise nothing changes and the wheel does nothing on the dock.
- Only the slot run scrolls. Lead buttons (Start, Search, Task View, Places) and the whole tail, including Hide and the strip, stay fixed.
- Input: mouse wheel over the slot run (Shift not needed; vertical wheel moves sideways). One notch moves 1 slot (44 + gap DIPs) toward the end; precision touchpads move per pixel. Clamp at both ends, no rubber band, no wrap.
- Motion: target offset eases on the settle curve (260 ms); a new notch retargets, never stacks. Frames only while it runs. Fast motion: time x0.6.
- Edge treatment: no scrollbar, no hairline, no chevron arrows. A soft fade 24 DIPs wide at each clipped edge only (left fade shows only when scrolled off the start, right only when more is hidden). Fade opacity animates in or out on settle 260 ms.
- How the fade is drawn: erase the slot run's alpha with a linear opacity mask (1 to 0 over 24 DIPs, a straight ramp, no glow). Never paint a body-coloured gradient over the slots: it shows as a smear on Frosted tint, Liquid glass and any wallpaper behind the dock.
- A slot cut by the fade stays clickable; its hover grow is suppressed while inside the fade band so it is not clipped mid-grow.
- A slot that gets focus by drag or open popup scrolls into view with the same settle ease.
- Capsule grammar: the clip rect is the dock's inner capsule (radius = height/2) so edges round with the dock; no inner box is drawn.

## 6. Settings wording (Dock page)
- Row: "Dock shortcut" with the key shown as Ctrl+Alt+D; helper line: "Hides the dock. The tray icon brings it back." (8 words, helper under the 7 rule only if cut: use "Hide or show the dock.", 5 words.)
- No setting for the Hide button itself (always present).
- Tray menu and Settings never mention scrolling; the wheel is discoverable by use.

## 7. Implementation notes for the worker
- Add `Button::Hide` to the enum, `EXTRA`, `on()`, `keys()` (None), `tail()` (before Desktop), `set()` (2); `BTN_DIPS` width tests that assert `[.., Settings, Desktop]` order need updating.
- Glyph goes in `src/graphics/glyphs.rs`, same renderer as Settings, composing the caller transform.
- Click handler calls the same code path as hotkey group 2 (host.rs `hotkey`), not a copy.
- Scroll offset lives in dock state as one f32; reset to 0 when pins fit. Keep geometry hit-testing offset-aware.
