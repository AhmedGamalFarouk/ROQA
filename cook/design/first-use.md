# First use: Shelf handoff, escape route, Timer hint

Design handoff, 2026-12-13, for module 01 proposals #2, #3 and #4 (`reports/modules/01-first-use.md` §6). Authority: AGENTS.md, `cook/brand/BRAND.md`. Replaces the tab and "Right-click for more." lines of `first-run-greeting.md`; everything else there stands (first run only, never over full screen, queues behind held notices, replay from About, no new flag, eyes play `HELLO` once). #1 (count accepted additions only) has no visual change.

Stills: `cook/design/first-use/*.png`, drawn by `render.py` in that folder (Pillow, static, synthetic copy and the capture gray). They are layout and copy mocks, not live captures. Nothing here was captured on a monitor.

## The new hello

| # | line | where it shows | moves on when |
|---|---|---|---|
| 1 | `Hover to open me.` / `Click me to open.` | compact row on the closed notch | the user opens the notch; a new Shelf entry jumps to 3 |
| 2 | `Drop a file on the notch.` | footer while open, compact row while closed | a new Shelf entry: go to 3. Declined (row click, or one more open and close with no new entry): go to 2b or 4 |
| 2b | `Try a timer. Click me.` | compact row (footer if open) | row click opens the Timer page. Then a timer starts, or the notch closes: go to 4 |
| 3 | `Drag it from Shelf into another app.` | footer only, under the Shelf | the notch closes, or a row click: go to 4 |
| 4 | `Right-click for Settings or Quit.` | compact row | it has shown once (existing hold), any click, or a right-click |

Every hello line except 4 carries **Skip**. Copy: all lines 7 words or fewer, sentence case, a period, no em dash, no exclamation mark. Word counts: 4, 4, 6, 5, 7, 5. Skip is one word.

Line 2 is left out when the Shelf tab is off or the Shelf is already full. Line 2b is shown only when line 2 is declined or left out, and only if the Timer tab is on and no timer is running. Line 3 needs a new accepted entry (#1). Nothing reads a file's name or contents for the hello.

## Shared look (all lines)

- Compact row = the notice-redesign compact geometry: body 296 x 64, r32, flares 10; row `(10, 28, 276, 30)` r15; the eyes stay in the 150 x 28 glance at rest after `HELLO`. Copy 13/400 Segoe UI Variable Text, leading, x = row + 14, no icon (hello lines are not alerts).
- Open footer = the existing open-notch footer under the current page (row 328 x 32, r16, 16 in from the panel edge). The page above is never covered.
- **Skip** = the existing neutral chip (`g.chip`, same as Undo and Cancel): 44 x 24 capsule, ink 0.18 over the row, label 12/600 primary ink. Trailing, 3 DIP in. **Never Lamp.** The hello has no primary action, so the only accent on screen stays the eyes (and Pause, the Timer page's own primary, on 18).
- Motion: rows in and out with `slide`; one line replacing another is the existing compact promotion (silhouette holds, the old hit layout dies). Footer appears with `slide`. A new Shelf capsule uses its own existing arrival. Fast motion x0.6. Nothing loops, no dots, no spotlight, no arrow.
- Input is mouse only. No focus ring, no Esc grab, no keyboard claims in copy.

### Skip vs a click on the row (decision)

| target | hit area | does |
|---|---|---|
| glance (top 28 DIP) | the original 150 x 28 | opens the notch, as today. Never extended by the row. |
| row, left of Skip | row minus Skip's area | finishes **this line only**: the next line in the table. Never jumps to line 3 (a click is not a file). On 2b it opens Timer. |
| Skip | 51 x 30: the capsule plus 3 DIP each side, the full row height | ends the **whole hello** now, line 4 included. Drops only the hello's queued lines (own identity); no other notice is touched. |

Still: `21-hit-areas.png`. Skip drawn 44 x 24 but hit 51 x 30, so at 100% it is 51 x 30 px and at 150% 77 x 45 px. A press and release must land on the same target and the same line; a press that spans a line change does nothing (notice-redesign rule).

## #2 Shelf handoff: states

| state | still | design |
|---|---|---|
| Opening by hover | `01-open-hover.png` | Line 1 on the compact row, Skip trailing. Eyes play `HELLO` once, then rest. |
| Opening by click | `02-open-click.png` | Same, `Click me to open.` for click-to-open users. |
| Invitation, closed | `03-invite-closed.png` | Line 2 on the compact row. Dragging a file over the notch already opens it to Shelf (`host.rs` drop hover), so no extra cue. |
| Invitation, open | `04-invite-open.png` | Line 1 ends by opening the notch, so line 2 usually appears as the footer, under whatever tab is showing. The tab is not switched. Empty Shelf shows its own drop zone only if the user is on Shelf. |
| Accepted entry and retrieval | `05-accepted-retrieval.png` | The new file capsule is the feedback: no "Saved", no "Sent". Line 3 sits in the footer below the capsule row, so the item stays fully visible and draggable (capsules at y 44..76, footer from y 122). Line 3 never shows on the closed notch: it points at something the user must see. |
| Duplicate / no change | `06-duplicate.png` | A drop that adds nothing (duplicate or rejected) leaves the Shelf as it is and line 2 exactly as it was. No new copy, no shake. A mixed drop with one new file advances. |
| Early drop | `07-early-drop.png` | A file arriving during line 1 (drag, or the `+` picker) opens to Shelf as usual and goes straight to line 3. Line 2 never shows. |
| Shelf off | `08-shelf-off.png` | Lines 2 and 3 are left out. Next is 2b (Timer on and idle) or 4. The hello never switches the Shelf on. |
| Shelf full | `09-shelf-full.png` | Full before line 2: treat as off (no invitation that would push out an older file). A drop that displaces an entry during line 2: the existing `Shelf full. Removed 1 older.` shows first, untouched; line 3 queues behind it and follows. |
| Interruption | `10-interrupted.png` | Prayer, timer, device or warning notices take the row; the hello line waits in the queue and returns after. Hidden over full screen, locked or Settings open; shown again after. When it returns it shows the line the state now calls for (a file added meanwhile means line 3 if open, else 4), never a stale one. |
| Replay | `11-replay.png` | About › Replay the hello. Existing Shelf entries never count; only an entry added during this hello does. Skip during replay ends only the replay. |

## #3 Escape route

| state | still | design |
|---|---|---|
| Final cue | `12-escape-cue.png` | `Right-click for Settings or Quit.` on the compact row of the closed notch, no Skip (any click ends it). 177 DIP of copy in a 262 row: fits with room at the narrow 240 body too. |
| Menu | `13-escape-menu.png` | A right-click on the closed notch opens the existing app menu (`APP_ITEMS`: `Settings`, `Quit ROQA`) at the pointer, on that notch's own monitor. The cue retires as the menu opens. ROQA never opens the menu itself. |

Copy fit with the real labels: the menu says `Quit ROQA`; the cue says `Quit`, the label's first word, so the eye matches it. `...Settings or Quit ROQA.` (216 DIP, 6 words) fits at 296 but not at 240 next to nothing else; not worth it. A right-click on a Shelf capsule opens that item's own menu, not this one: the cue only shows while the notch is closed, where no item can be under the pointer.

## #4 Timer: hint vs secondary action

| option | still | verdict |
|---|---|---|
| A. Quiet hint, line 2b | `14-timer-hint.png` | **Recommended.** A line of its own, only after the file invitation is declined or left out. Row click opens the notch on the existing Timer page. One capsule (Skip), same grammar as every other line. |
| B. Secondary capsule on line 2 | `15-timer-action.png`, `16-timer-action-narrow.png` | Rejected for now. `Timer` + `Skip` leave 140 DIP copy only 13 DIP of air at 296, and at the narrow 240 body the copy no longer fits (rule: trim copy before touching an action, and this copy cannot be trimmed). Two equal capsules also make the first decision a three-way choice before any value. Keep as the fallback if the field check shows file-avoiders miss Timer. |

| state | still | design |
|---|---|---|
| Presets | `17-timer-presets.png` | The hint opens the existing Timer page as is: `How long?` and the preset chips. Nothing starts by itself, no countdown, no highlight on a preset. |
| Running | `18-timer-running.png` | Only a successful start counts. No footer while the user watches it; line 4 waits until the notch closes. |
| Busy | `19-timer-busy.png` | A timer already running when 2b would show: 2b is left out, the timer is never paused, reset or replaced. Line 4 shows over the running glance. |
| Unavailable | `20-timer-unavailable.png` | Timer tab off: no hint and no button. Line 2 keeps Skip; line 4 still names the menu. |

## Themes, widths, DPI

`22-themes-dpi.png`: line 2 in Classic, Light and Liquid glass at the default 296 body and a narrow 240 body drawn at 150%. All fit; Light uses its own deepened eyes (`#9A5200`) and Skip stays neutral (dark ink on ink 0.18). Glass keeps its baked sheen, no live blur. Longest compact copy is line 4 (177 DIP) with no Skip; longest with Skip is line 2 (140 + 51). Line 3 (205 DIP) only ever shows in the 328 footer. Hit areas stay in DIP, so mixed-DPI monitors get the same physical targets as the row.

## Build notes (for the implement worker, not a redesign)

- `src/host/preferences.rs`: `GREETING` becomes the five lines above; `greeting_line` a small phase (line 1, 2, 2b, 3, 4, done) instead of more flags; a click never sets the "kept" path. Skip sets done.
- Skip hit is a new compact and footer action slot next to the existing Snooze slot logic; reuse its press/release guard.
- `README.md` "First steps" and `first-run-greeting.md` change in the same commit.
- Tests: the cases in report §5 plus: Skip retires only hello items; a row click on 2 never shows 3; 2b absent when a timer runs or Timer is off; line 3 never on the closed notch.

**Owner answer (2026-12-13):** take all six recommendations below.

## Open questions (with my recommendation)

1. **Skip on line 1 too?** Recommend yes: it is the earliest exit and costs nothing on a 107 DIP line. Without it the only exit before line 4 is reading on.
2. **Should a duplicate drop say something** (`Already here. Try another file.`, 5 words)? Recommend no: the Shelf already shows the file, and new copy is a second string to test. Revisit if the field check shows confusion.
3. **One hint string for both paths?** Recommend `Try a timer. Click me.` for both "declined files" and "Shelf off or full". `No file handy? Try a timer.` reads better after a decline but is wrong when the Shelf is off, and two strings double the tests.
4. **Line 3 when the notch closes before a drag:** recommend moving on to line 4, not repeating line 3 on the closed notch. We cannot see the drag out (no outgoing drag hook, by design), so closing is the only honest end.
5. **Timer as a capsule (option B):** recommend not now; promote only on field evidence, as report §7 says.
6. **Live check:** the stills are mocks. Before scoring, an implement worker should capture lines 2, 3 and 4 on the second monitor in Classic, Light and glass with `run-capture.ps1`.
