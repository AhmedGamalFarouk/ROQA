# Click shows the window list (Module 03, P1 and P2)

Design handoff, 2026-12-14. Owner approved `reports/modules/03-dock.md` §7. Authority: AGENTS.md, `cook/brand/BRAND.md`, `cook/design/spacing-system.md`, `cook/design/unified-dock-previews.md` (panel look), `cook/design/grouped-dock-previews.md` (lifetime rules).
Stills: `click-window-list/list.png` (4 windows, clicks 1 to 3), `click-window-list/strip.png` (3 windows). Source: `click-window-list/mock.html` (window contents are schematic).

No new visuals. The click opens the same panel that hover opens. Everything about how it looks comes from `unified-dock-previews.md`.

## P1: what a click on an app slot does

| State when the click lands | Result |
|---|---|
| No window (pinned app) | Launch. Unchanged. |
| App not in front | Its most recent window comes forward (`recent`, the window its list shows first). No panel. Unchanged. |
| App in front, 1 window | Minimize. Unchanged. |
| App in front, 2+ windows, its panel not showing | **Show the panel now**, with no 400 ms wait. No window changes. |
| App in front, its panel showing (from a click or from hover) | **Close the panel.** No window changes. This is the third click. |

- "In front" means the foreground window is one of the slot's windows, decided on release from the current catalog, as today.
- A fourth click opens it again. Clicks on the slot alternate between open and closed; the windows only change when you pick a row.
- Hover-then-click: if the 400 ms hover panel is already up and the app is in front, the click closes it (row 5). If the app is not in front, the click brings the recent window and the panel closes, as today.
- Unchanged: wheel stepping, middle-click new instance, right-click menu, folder and group slots. Ctrl+Alt+1..9 has no dock anchor, so it keeps cycling as today.

## Panel: same as hover

- Same mode rules: 2 to 3 windows with live thumbnails show the strip (376 or 560 x 152), 4+ windows or any thumbnail failure show the list (288 wide, rows 36, 6 rows max with the rail). Same order: the most recent window first, which is the window in front, then catalog order. The order, mode and bounds are frozen while the panel shows.
- Same placement: 8 above the clicked dock, centred on the clicked slot, clamped to that dock's work area, list-below fallback, never on another monitor. Same per-theme colours. No accent: nothing is selected, and the first row gets no mark (P4 stays deferred).
- Same appearance: the panel appears already laid out, with no animation, like hover today.

## Ownership and dismissal

- Owner: the clicked dock's HWND, recorded with the slot in the same `Intent` spot that hover uses. No ownerless path. While shown, `interaction_owners` holds the dock up, as for a hover panel.
- A click-shown panel lasts exactly as long as a hover panel. No extra hold time and no new timer. Panel body, gaps, tiles and close controls are one hover surface. Leaving both the slot and the panel starts the existing 250 ms grace, and the panel then closes.
- It closes on: a row or tile click (activates that window), the third click on the slot, the pointer reaching another slot (that slot starts its own 400 ms hover), the leave grace, a menu opening, a full-screen app, an explicit hide, a slot remap, or loss of the origin dock. Close (x) closes only that window. The panel stays up, the window's place empties, and the panel closes when no windows are left.
- There is no keyboard focus. The panel never takes focus, so Escape does nothing, as for hover. A window that comes to the front while the panel shows does not reorder it.

## Hover re-entry

- After the third click (closed by click), the pointer is still on the slot. Hover does not reopen the panel until the pointer leaves the slot and comes back. This is the existing `Intent::dismiss` behaviour.
- After a close by leave grace or by another slot, coming back to the slot is a normal hover: the panel opens after 400 ms.
- Show must mark the spot as shown at once (no `due`). A click-show must not be swallowed by the click's own dismiss: the click that opens is not a dismiss.

## Checks for the implement worker

- Four Notepad windows on the second monitor. Click 1 brings the recent window forward. Click 2 shows the list. Click 3 closes it, and hovering on the same slot does not reopen it. Leave the slot, come back, wait 400 ms: it opens.
- With 3 windows, click 2 shows the strip. A tile click activates that window and closes the panel. Close (x) keeps the panel open.
- Click-shown, then move off the slot without entering the panel: it closes after 250 ms. Move into the panel across the gap: it stays.
- The dock stays up (auto-hide) while the panel shows. Right-click on the slot replaces the panel with the menu.
- Ctrl+Alt+N on a focused multi-window app still cycles. The wheel still steps.

## P2: folders open recent windows and name failures

- When a folder opens, each running member brings its **recent** window (the first in its preview order), not the first by handle. Idle members launch, as today.
- Failure copy names the app by its dock name (the pin's display name, as in the folder hover list). One open action (a folder click or its menu's Open) produces at most one launch-failure notice, built after every member was tried:

| failed launches | notice |
|---|---|
| 1 | `Couldn't open Notes.` |
| 2 | `Couldn't open Notes and Mail.` |
| 3+ | `Couldn't open Notes and 2 more.` (first failure named, then the count) |

- This follows the shared-slot rule: one merged line, so no failure overwrites another. A single pinned app outside a folder that fails to launch also says `Couldn't open {name}.` instead of `Windows couldn't open this app.`
- Activation failures keep their existing line (`Can't switch. Try the Windows taskbar.`), shown once per folder open, after the launch line in the queue. Both lines follow the existing notice rules (`Mark::Notice`, queued, never replacing each other).
- Long names: the notice row's existing one-line ellipsis cuts the name, never the verb. Voice: 7 words or fewer once a name counts as one word, ends with a period, no exclamation mark. A missing name falls back to `Couldn't open this app.`
- Check: a folder with two members whose targets were deleted shows one notice naming both. Three failed members show the "and 2 more" line. A folder of two running apps, each with 3 windows, brings each app's most recent window.

Out of scope: screen hints (`preview-screen-hint.md`), the first-row mark (P4), moving Close (P5), labels for buttons (P6, rule kept), the keyboard picker (P7).
