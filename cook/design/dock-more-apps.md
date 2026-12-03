# Dock more apps

When the app lane cannot show every dock item, its last visible cell becomes a neutral ellipsis that opens an anchored **More apps** list. Every app stays reachable from the dock; nothing else on the bar moves or grows. Source: council M3 (Sol finding 1, Opus findings 1 and 6). Units: DIP.

Owner decision: **More apps cell (recommended, this spec) or Opus's apps-first fit that sheds readings, Timer last?**

## When it shows

- `n` = dock items, `v` = cells the app lane fits today (`visible_slots`, fit decided with the full timer width as now, so a growing timer chip never toggles it mid-tween).
- `v >= n`: unchanged. No ellipsis, no width added.
- `1 <= v < n`: cells `0..v-1` show apps in today's order; cell `v-1` is the ellipsis. The ellipsis holds items `v-1..n`.
- `v == 1, n > 1`: the one cell is the ellipsis; every item is in the list. `n == 1`: the app keeps the cell.
- `v == 0` (fixed controls alone overflow): out of scope, unchanged.
- The widget fit target stays one app cell (`fit_widgets` and the shed order in `dock-control-grouping.md` are untouched).

## The ellipsis cell

- One ordinary 56 x 64 slot, same position rules (alignment, centring, RTL mirroring) as the cell it replaces.
- Glyph: 20 DIP grid, three filled dots 3.5 DIP across (2 x stroke 1.75), centres at x 4, 10, 16 and y 10. Dock glyph ink, as Search: Classic n7 `#DCE1E8`, Light `#14161A`. Never accent.
- Hover and open: the existing dock button hover capsule. It stays while the list is open.
- Markers, reusing today's slot markers: if any clipped item has a window, the neutral running dot; if the foreground window belongs to a clipped item, the Lamp foreground capsule instead (Light `#9A5200`). No count badge, no label on the bar, no tooltip.
- It is not a drop target and cannot be dragged. A file or app dragged over it gets no insertion cue.
- Click opens the list; a click while open closes it. No hover-open: the list is a choice, not a glance.

## The More apps list

Reuses the existing owned dock list (`dock_menu`, plain list layout): panel 250 wide, 6 inset, rows 34, radius 23, 8 above the dock, 13/400 text, 20 DIP icons, accent 22% hover capsule. Placement uses `dock_menu::place` at the ellipsis cell's centre, clamped to the origin monitor's work area. Owner HWND is the exact dock that drew the ellipsis.

- Row 0: `Item::Label` "More apps" (read-only, never highlighted), the same header a folder's list has.
- Then one row per clipped item in dock order: its existing 20 DIP icon (an app folder shows its grid art, a pinned filesystem folder its folder image) and its display name. Recent apps that clipped are listed too, in their order.
- Click an app row: exactly what a click on its dock cell does (activate, cycle, minimise or launch). The list closes.
- Click an app folder row: the same list relists in place to `Label` folder name plus its `Member` rows, as the folder's hover list today. One level, no back row; leave or Esc closes, the ellipsis reopens the top list.
- Click a pinned filesystem folder row: opens it in File Explorer. Its visible-slot stack behaviour is unchanged.
- Right-click any row: that item's own menu, the existing `open_item_menu`, anchored to the ellipsis cell.
- Revalidate the row's identity on press and release; if the item list changed under the pointer, relist and choose nothing.
- No reorder, no Close all, no window previews, no new copy beyond "More apps".
- Ownership: hold the originating dock (no tuck) while the list is open, through `interaction_owners`; leave, Esc, a choice or the dock hiding releases it, then the normal tuck delay starts.

### Short work area

The list scrolls as every dock list already does (`visible_rows`, wheel 3 rows). New for every plain list that scrolls: while rows remain below, the last slot shows the top half of the next row, clipped by the panel; at the end, the first slot shows the bottom half of the row above. A click on a half row scrolls three rows toward it and does not choose it. No scroll bar, arrows or fade.

## App name on its right-click menu

The app's right-click menu gets one first row: `Item::Label` with the app's 20 DIP icon and display name (`Spec::app`), read-only, never highlighted. Same row as a folder's header; no new style. Rows below are unchanged here (reorder is council R2, a separate change). Applies to slot menus, member menus and rows opened from More apps.

## Windows quick links in the background menu

Not added. The background menu (Pin Downloads, Settings, Quit) is found the same way Start's right-click is: by right-clicking. An alias there adds a row without making quick links any easier to find. Revisit only with evidence people look for it.

## States

| State | Classic | Light | Mock |
|---|---|---|---|
| Normal, all fit (attached) | unchanged bar | unchanged | layouts.png row 1 |
| Narrow, 3 cells / 8 items (attached) | 2 apps + ellipsis, running dot | same tokens | layouts.png rows 2, 5 |
| Foreground app clipped | Lamp capsule under ellipsis | `#9A5200` capsule | layouts.png row 3 |
| One cell (attached) | ellipsis only | same | layouts.png row 4 |
| Floating | natural-width capsule, same rules | same | layouts.png row 5, open.png |
| RTL | whole bar mirrored; ellipsis at the far end of the app lane in reading order (left of it) | same | layouts.png row 6, open.png |
| Overflow open | list above ellipsis, hover held | same | open.png |
| Folder row chosen | list relists to folder members | same | open.png |
| Short work area | half-row peek, wheel and click scroll | same | open.png |
| App menu header | name row with icon | same | appmenu.png |

Other themes change surface and ink only. DPI: every number above scales by `dock::px`; labels and the 20 DIP glyph fit at 100 to 200%.

## Implementation notes (for the implement worker)

- One geometry for paint, hit test and RTL: `visible_slots` returns cells; a single helper says whether the last cell is the ellipsis. `hit_at` returns a distinct hit for it; `span`, `slot_center_x` and drag drop index treat it as not a slot.
- No new timer, worker, motion curve, setting, store field, dependency or tooltip. No change to Show Desktop's edge, dividers or the widget fit.
- Tests: at `v = n - 1` and `v = 1` every item is reachable through cells plus list; the ellipsis cell never takes a drop; the list's owner is the clicked dock on a second monitor; a changed item list at release chooses nothing.
- Live check (second monitor, `scripts\run.ps1 start -Test`): reveal, open, cross into the list, choose, dismiss, then delayed tuck.

## Alternative (Opus): apps before readings

`fit_widgets` fits all items before keeping any reading, shed order System, Water, Calendar, Weather, Prayer, Timer. Tradeoff: every app stays one click away with no new control, but readings appear and vanish as apps open and it reverses the approved shed order in `dock-control-grouping.md`.

## Mocks

`dock-more-apps/layouts.png`, `open.png`, `appmenu.png` at 100% (1 px = 1 DIP), from `dock-more-apps/mock.html` (`?view=layouts|open|appmenu`). App icons are neutral placeholders; group labels are annotations, not UI. Not a live capture.
