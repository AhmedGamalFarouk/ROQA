# Other screen hint in window previews (Module 03, P3)

Design handoff, 2026-12-14. Owner approved `reports/modules/03-dock.md` §7: hint only. Every screen's windows stay listed. No filter, no new setting, no tooltip. Authority: AGENTS.md, `cook/brand/BRAND.md`, `cook/design/unified-dock-previews.md`, `cook/design/spacing-system.md`.
Stills: `preview-screen-hint/classic.png`, `preview-screen-hint/light.png` (strip and list, both screens). Source: `click-window-list/mock.html#hint-classic|hint-light`.

## Decision: a caption, not ordering, not a glyph

- **Caption** `Other screen`: it is plain, in sentence case, and needs no learning.
- Not ordering: the first row must stay the most recent window, because that is the window click 1 brings (`click-window-list.md`). Re-sorting by screen breaks that promise.
- Not a glyph: a monitor icon is a new icon to learn and reads like a button.
- Never a screen number or name ("Screen 2", "Primary"). Windows' numbers do not match what people see. With 3 or more screens, every non-local window still says `Other screen`.

## When it shows

- At panel open (from hover or from a click), compare each listed window's monitor with the origin dock's monitor (`MonitorFromWindow` on the origin dock HWND; never the primary monitor). Mark every window that is mostly on another monitor.
- If no listed window is elsewhere, nothing changes. A single-monitor PC therefore never sees it. A one-window hero whose window is on the other screen shows it too: clicking it would bring that window up there.
- Monitor of a window: `MonitorFromWindow(…, MONITOR_DEFAULTTONEAREST)`. For a minimized window, use `MonitorFromRect` on `GetWindowPlacement().rcNormalPosition`, where it will restore to.
- Frozen with the rest of the snapshot. A window dragged to another screen while the panel shows keeps its caption until the next open. Computed once per open: no timer, no poll, no hook.

## Look

- Text: `Other screen`, Segoe UI Variable Text 10.5/500 (brand caption), `ink` at alpha **.72**. Off-ladder: secondary .62 drops below 4.5:1 on the hovered tile in Light (3.8) and Classic (4.1). At .72 the lowest is 4.8 (Light hover). No accent, no fill, no chip, no icon.
- Measured width about 60 DIP. Right-aligned, on the title's baseline, one line, never cut. The title ellipsizes first.
- **List row:** caption right edge 8 before the close circle. Title keeps its 14 inset, and its right edge sits 8 before the caption. That leaves about 140 DIP for the title.
- **Strip and hero tile:** in the 30 DIP title band, caption right edge 8 from the tile's right. The title starts at 8 and ends 8 before the caption. A strip tile title gets about 92 DIP.
- No other change: same row and tile hover, close, order, rail and placement in all seven themes. On Frosted and Liquid the caption sits on the tile veil, like the title.

## Checks for the implement worker

- Two monitors, four Edge windows, two on each screen. Hover or click Edge on the second-monitor dock: the two windows on the primary screen say `Other screen`. Do the same from the primary dock: the other two do.
- One monitor: no caption ever. A minimized window marks the screen it restores to.
- Check Light and Classic on a hovered row: the caption stays readable. A long title ellipsizes before the caption and never overlaps it.
- Check different DPIs per monitor: the caption measures in the panel's own DPI.

Out of scope: a this-screen-only filter (owner said no), tooltips (rule kept), any reordering.
