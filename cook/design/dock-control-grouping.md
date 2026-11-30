# Dock control grouping

Make the right side read from glanceable information to device controls to Windows shortcuts. Reorder the controls without changing the Dock footprint or the app pins.

## Exact order

The order below applies left to right to **both attached and floating** Docks. Brackets name groups in this spec only; no labels, wrappers or gaps are added.

**Start, Search, Task View, Places** | **Existing app slots** | [Weather, Prayer, Calendar, Moon, Water, System, AI Limits, Timer] [Control Center, Volume, Brightness, Device Battery] [Hidden Icons, Show Desktop]

- **Attached:** Keep the lead at the left, the tail at the right and the current app alignment setting. **Floating:** Keep the existing capsule, natural-width fit and placement. RTL mirrors the entire result, as today.
- **Glanceable:** Moon follows Calendar; AI Limits follows System. Keep the relative order of the six existing widget tiles. System stays with the readings, not among the device shortcuts.
- **Device controls:** Control Center (`Quick`) leads, with standalone Volume and Brightness next and wireless-device Battery status last.
- **Windows shortcuts:** Hidden Icons (`Tray`) follows the device controls. Show Desktop remains the outermost edge target at its current strip width. Places stays with navigation on the left.

## Dividers, absent controls and tight widths

- Reuse only the existing two 8 DIP separator allocations and hairlines, between lead/apps and apps/tail. Keep their positions and visibility rules: no lead divider when all lead controls are hidden; no tail divider when all tail controls are hidden. No divider inside the tail and no divider migration when a group is empty. Preserve today's app lane and divider behavior when there are no visible apps.
- Filter out off or absent controls, as today. No placeholder or reserved space. If the entire glanceable group is absent, the tail starts with the first enabled device control or Windows shortcut. If Control Center is off, Volume and Brightness still use their own existing visibility rules. If Hidden Icons is off, Show Desktop still owns the edge; if Show Desktop is off, the remaining controls end at the normal pad.
- Keep the same widths and DPI scaling. Preserve the one-app-slot fit target and shed only today's sheddable tiles, in order: Timer, System, Water, Calendar, Prayer, Weather, skipping tiles already absent. Moon and AI Limits do not become width-sheddable. Clip the same trailing app slots on overflow; add no new fallback when the fixed controls cannot fit.
- Hit testing, focus traversal and popup origin follow each moved control's new cell. Preserve popup content, originating surface, triggers and lifetimes. All pin, folder, app, drag, preview and activation behavior stays as is. No Settings, store, labels, glyph, theme or motion changes.

## Implementation checks

- Check full, default and sparse sets in both modes, including Show Desktop as the sole tail control and a completely empty tail. Separator gaps are not hit targets and consume no additional width.
- At 100%, 125%, 150% and 200% DPI, verify the same total width and app capacity for identical visible controls, and that moved controls receive hits at their new centers. Check LTR and mirrored RTL, all widget-shedding thresholds with Moon and AI Limits enabled, and existing app overflow.
- On the second monitor, check that moved popups open from their new cells and that Show Desktop and existing app drag/preview paths still work. The mock does not verify native shell behavior.

## Mock still

[Attached, floating and compact](dock-control-grouping/layouts.png) uses illustrative icons/readouts and placeholder app slots. The compact row is a 702 DIP attached bar at 100% scale with the same lead and fixed tail controls as the wide row: one app slot and Weather fit; the other five sheddable widgets are absent. Group names are annotations, not UI.
