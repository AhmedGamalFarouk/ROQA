# Hidden way back

Design handoff, 2026-12-01. Authority: AGENTS.md. Checked against `src/tray.rs`, `src/host/menus.rs`, `src/hotkeys.rs`.

## What exists today
- Tray right-click: row `Show dock and notch` (turns into `Hide dock and notch`). Works.
- `Ctrl+Alt+D` hides or shows the dock and `Ctrl+Alt+N` the notch, but both hotkeys are opt-in, so many owners have no key.
- Edge strip reveals an auto-hidden dock.
- Tray left-click does nothing, which is the surprise: owners click the icon and see no reaction.

## Change (one thing)
Tray left-click, while the dock and notch are hidden (user-hidden or auto-hidden), shows them; the same slide as the hotkey. While visible, left-click does nothing (it never hides: an accidental click must not remove the dock). Double-click is not special.
- No new copy, row, icon or setting. The right-click row stays and is the only way to hide.
- First time it brings ROQA back, the notice row says `Welcome back.` (3 words), once per session. Skip it if it would be shown over a full-screen app.
- Motion: existing dock and notch reveal (`slide`); no new curve.

## Build notes
- `src/tray.rs`: `CALLBACK` handler currently only calls `wants_menu`; add `NIN_SELECT`/`WM_LBUTTONUP` branch returning a new `Choice::Show` or reuse `Choice::Hide` only when `hidden`.
- `src/host/menus.rs` (the `Choice::Hide` arm toggles `self.hidden` then `apply_visibility`); tuck reveal in `src/dock_tuck.rs` for the auto-hide case (reuse the existing reveal call, do not add a timer).
- Event-driven: shell callback only. Never poll the strip. Never use the primary monitor to decide; show on every monitor the owner enabled.
- Test: left-click hidden shows, left-click visible no-op, right-click menu unchanged, full-screen defers.
