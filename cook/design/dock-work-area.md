# Reserve space for the dock

Add one switch in **Settings → Dock → Layout → Dock layout**, immediately after **Hide behind windows**.

- Label “Reserve space for the dock”
- Caption “Maximized windows stop above the dock.”
- Off by default, including for existing settings where the preference is absent.

Use the standard captioned Settings checkbox row (`Kind::Check`) with the same keyboard focus, activation, search and save behavior as its neighbors. Keep the existing card padding, caption wrapping and right-aligned 42 × 24 DIP switch. The white thumb sits left on the neutral track when off and right on the theme accent when on. Reuse the shared switch renderer for focus, theme and thumb motion.

## Behavior

- Off uses the current overlay behavior. Turning it off releases ROQA’s reservation immediately.
- On asks Windows to reserve a bottom strip on each monitor configured to show a dock, whether floating or attached. The usable desktop ends at the top of the dock in its normal resting position, including the gap below a floating dock in the reserved strip.
- The reserved boundary stays fixed as the dock magnifies, tucks and reveals. Turning off the dock for a display or quitting ROQA releases its strip. Recalculate when the display layout, DPI, dock style or Windows work area changes.
- Keep the Windows taskbar’s existing reservation when visible. On a monitor with a bottom taskbar, place the dock reservation above the taskbar’s strip. Keep reservations on other edges when the taskbar is elsewhere.

## Mock and implementation check

[Classic Layout panel, default off](dock-work-area.svg). The still shows the content panel at 100% scale and uses the existing neighboring controls for context.

Use the project’s `rust-best-practices` skill for implementation. On the second monitor when available, maximize a window and verify that toggling the switch moves the usable bottom boundary as specified. Check floating and attached styles, hover and auto-hide, the visible and hidden Windows taskbar, and a display without a dock. Check that turning the switch off or quitting restores the work area and that the preference survives a restart. Run `scripts/verify.ps1` and report the executable byte delta.
