# Glance

Implement the approved FigCraft stills at 100% in DIP. Scale drawing and hit areas together. Keep Segoe UI Variable, tabular digits, existing motion, keyboard actions and live data. The gray desktop is outside the notch. Leave the dock and collapsed pill unchanged.

| Surface | Classic | Light |
|---|---|---|
| General | [Settings](glance/Classic-settings.png) | [Settings](glance/Light-settings.png) |
| Now and rail | [Now](glance/Classic-now.png) | [Now](glance/Light-now.png) |
| Timer | [Timer](glance/Classic-timer.png) | [Timer](glance/Light-timer.png) |
| Prayer | [Prayer](glance/Classic-prayer.png) | [Prayer](glance/Light-prayer.png) |
| Dhikr | [Dhikr](glance/Classic-dhikr.png) | [Dhikr](glance/Light-dhikr.png) |

## General

At 880 × 680, use a 184-wide sidebar, 28 inset on each side of the main column and a fixed 58-high footer. Give the selected section a neutral capsule and Lamp glyph. Keep all sections, search, scrolling, both close actions and immediate changes.

Group the two visibility switches in one rounded fill with 46-high rows. Right-align 40 × 23 switches. Under Displays, inset tiles 16 with a 12 gap. Use two columns where they fit, wrapping additional displays. Put name and Primary above resolution and scale, then On/Off opposite the switch. Use stronger fill for enabled displays. Derive the taskbar note and primary label from actual state. Keep all Startup and privacy rows reachable below.

## Open notch

Use the existing flared 360 × 128 body with 40 bottom corners. Coordinates below start at its left edge, 50 inside the PNG. Center the attached 30-high rail below it. Seven icons span 232 with centers 30 apart. Adapt to enabled tabs and user order. Mark selection with a Lamp outline glyph and 12 × 2 underline. Keep the full tab clickable.

- **Now** starts at x20 with label, large local time, date and optional second date. Align eyes to the time on the right and the optional next prayer to the bottom right. Respect date order, clock format and unavailable data. Keep long dates clear of the countdown.
- **Timer** pairs the title with the configured Focus summary. At y41 use four 74 × 32 preset capsules with 8 gaps. Center Focus, Remind and Stopwatch with outline icons on y98. Preserve custom duration entry and all active, paused, completed and cycle controls. The still shows idle only.
- **Prayer** puts the next prayer and countdown left, Hijri date and arc right. Use Lamp for elapsed arc and sun. At y79 place five 60 × 36 name/time capsules with 7 gaps. Emphasize the upcoming prayer with stronger fill, bold time and a short underline. Preserve tracking marks, Friday naming, Ramadan fasting controls and missing-city states.
- **Dhikr** keeps the count and lighter goal left of a tappable 214 × 34 phrase capsule with progress inside. Place four two-line choices at y77 with stronger fill and underline on selection. Keep Reset reachable alongside the conditional Morning or Evening link. Preserve Free counting, reading and city setup. Keep the tab optional.

## Fills

| Role | Classic | Light |
|---|---|---|
| Body and rail | #000000 | #ECEEF2 |
| Sidebar, footer, inactive display | #111113 | #E1E5EB |
| Groups, search, ordinary choices | #171719 | #DDE1E7 |
| Selected, preset, Close, track | #29292D | #CFD4DC |
| Primary and secondary ink | #FFFFFF / #B5B5BD | #14161A / #50545C |
| On switch and Lamp | #FFB454 | #9A5200 |
| Off switch | #484850 | #868D98 |

Light uses dark ink and white switch knobs in both states. Classic uses a dark knob when on and white when off. Separate surfaces with fills alone. Scope these colors to the pictured surfaces. Keep the other five themes’ own materials, ink and accent settings.

Check both columns at 100% and scaled DPI, including one and multiple displays, reordered tabs, long dates, custom timers and optional actions. Verify each visible target matches its click area.
