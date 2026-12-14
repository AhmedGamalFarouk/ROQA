# Shelf: drag all, and "until quit"

Design handoff, 2026-12-14, for module 04 proposals P2 (batch drag) and P3 ("Until quit"), `reports/modules/04-shelf.md` §6. Authority: AGENTS.md, `cook/brand/BRAND.md`, the approved spacing in `cook/design/notch-spacing.md`.
Auto-decided (owner asleep, per brief): one drag takes every file on the Shelf; "take all" is a visible control, not a hidden Shift; screenshots are marked until quit; "Keep on Shelf" for downloads waits for module 05. The first-run hello (`first-use.md`) already teaches drop and drag-out, so nothing here teaches it again.

Stills: `cook/design/shelf-batch-drag/*.png`, drawn by `render.py` there (Pillow, static, sample names, capture gray). They are layout and copy mocks, not live captures. Red dashed guides mark the 16 margins, the 40 to 112 band and the 88 action row line.

## What changes

1. **A "Drag all N" chip** on the Shelf's action row. Pressing it and dragging takes every file on the Shelf, not just the two on screen.
2. **A ghost image for file drags**, single or batch. Today only screenshots have one.
3. **One notice after a batch drop** when something stayed behind.
4. **Screenshot capsules read "10:24 until quit".**

Nothing else on the page moves. Files | Copied, the add disc, the capsules, Next and Undo keep their places; Next and Undo sit on the action row (88) as `notch-spacing.md` already sets.

## The chip

| | |
|---|---|
| Place | `(344 - 88, 88, 88, 24)`: right end of the action row, on the 16 margin. Next is 16 to 96 and Undo is 112 to 160, so all three fit with 96 DIP spare (`06-full.png`). |
| Look | The neutral chip (`Page::chip`, SELECTED 0.18 over the body), radius 12. A grip of two 8 x 1.75 capsule bars at x +12, ink secondary, then the label at x +26, caption 10.5/600, STRONG ink. **Never Lamp**: dragging is not the page's primary action and the Shelf page has none. |
| Copy | `Drag all 5`. N is the count that will actually travel: files not marked Missing. Screenshots and missing files are left out of N. Tabular numerals; "Drag all 12" is the widest and fits in 88. |
| When shown | Files view only, when 2 or more files can travel. Never on Copied (P1 guard), never on the empty drop zone, never with one file (the capsule is already the drag). |
| Hit area | The chip plus 3 DIP above and below (88 x 30), clipped so it never meets Undo. |
| Press, no move | Nothing happens. No notice and no hint; the label already says what to do. |
| Press + 6 px move | Starts one OS drag with every eligible file (`entries()`, not `visible()`), `CF_HDROP` + Copy only, as today. |
| Shift + drag on a capsule | Becomes the same take-all drag (today it takes the page, at most 2). Kept as a quiet accelerator; no copy mentions it. |

## States

| state | still | design |
|---|---|---|
| Rest | `01-rest.png` | 5 files + 1 screenshot. Page 1 shows the screenshot (newest) and report.pdf; Next on the left, "Drag all 5" on the right of the action row. |
| Hover on the chip | `02-hover.png` | Before you press, you see what goes. Files on screen lift to HOVER 0.12; screenshots and missing files fade to DISABLED 0.30. The chip goes to 0.24 and its label to full ink, and it grows 1.04 with `pop`. The hover cross and Share stay hidden while the chip is hovered. Leaving restores all with `settle`. |
| Mid-drag | `03-mid-drag.png` | The notch stays open until the drag ends (the drag holds the Shelf's interaction ownership; release starts the normal close delay). Files that travel dim to TERTIARY 0.42; what stays keeps full ink. The chip holds its 0.24 pressed tone. Under the pointer: the batch ghost (below). The "+ Copy to Documents" line is Windows', drawn by the drop target, not ROQA. |
| Drop with an omitted screenshot | `04-drop-omitted.png` | After the drop lands, one plain notice the same way "Shelf full. Removed 1 older." shows: compact row on the closed notch, footer if open. No Skip, no Undo, no icon. A cancelled drag says nothing. |
| One item | `05-one-item.png` | One file: no chip, no pager. One file + one screenshot: still no chip (only 1 can travel). Dragging the capsule works as today and now gets the single ghost. |
| Full Shelf | `06-full.png` | 12 files, page 1 of 6: "Drag all 12" takes all 12. Right after a remove: Next, Undo and "Drag all 11" share the row. |

Motion: the chip arrives and leaves with the page's existing reveal; a count change is a `settle` value change; hover grow and press use `pop`. No new clock, nothing loops. Fast motion x0.6.

## Copy for what stays behind

Shown only after a drop that landed (`DoDragDrop` returns `DRAGDROP_S_DROP`) and only if something was left out. Widths measured at 13/400 in the 296 compact row (254 DIP of room).

| case | copy | words | DIP |
|---|---|---|---|
| one screenshot | `Screenshot stayed. Drag it alone.` | 5 | 188 |
| 2 or more screenshots | `2 screenshots stayed. Drag them alone.` | 6 | 225 |
| missing files only | `Left out 1 missing file.` / `Left out 2 missing files.` | 5 | 123 |
| both kinds | `Left out screenshots and missing files.` | 6 | 216 |

"Missing" means entries already marked Missing (found when opened). The drag does not check every path first: a check could stall the UI thread on an offline network drive (AGENTS.md). A file deleted since then still goes as a dead path; the target app reports it, as today.

A screenshot alone still drags with its own capsule and its existing thumbnail ghost; "Drag it alone" points there.

## Ghost image

`08-ghost.png`. Decision: **yes**, file drags get a ghost, using the same `IDragSourceHelper::InitializeFromBitmap` call the screenshot drag already uses.

- Single file: a capsule 32 high, width = label + 44 (min 96, max 160), the theme's raised tile surface, file glyph at x 10, name at x 32 in 10.5/600.
- Batch: the same capsule reading `5 files`, with two back capsules peeking 4 and 8 DIP below, each 6 DIP narrower per side. The stack says "many"; the label says how many. No count badge, no accent.
- Drawn once per drag in the notch's theme (Light gets its light surface), into a 32-bit premultiplied bitmap at the monitor's scale, 90% alpha like the screenshot ghost. Hot spot = where the press began, so the ghost doesn't jump.
- If the text costs too much in the ghost path, the fallback is the same shapes with no label. Decide in the build, not by redesign.

## P3: "until quit" (addendum)

`07-until-quit.png`. A kept screenshot's capsule name becomes the time in STRONG ink plus `until quit` in SECONDARY ink (0.62), 4 DIP apart: `10:24 until quit`. Never Lamp, no dot, no icon. The thumbnail already says it is a screenshot, so the word "Screenshot" goes. 68 DIP of the 100 the name gets with the hover cross showing (screenshots have no Share), so it fits in Classic, Light and Liquid glass. File capsules say nothing: their paths survive a restart.

## Build notes (implement worker, no redesign)

- `src/shelf.rs`: `drag_paths(all: true)` returns every entry with no `shot` and not Missing; add a `left_out()` count (shots, missing) for the notice. Unit test: 5 files + 1 shot + 1 missing gives 5 paths and (1, 1). `add_shot` name stays as data; the capsule draws `shot.time` + "until quit" (or the name becomes the time: pick the smaller diff).
- `src/layout.rs`: one `shelf_take_all(dpi)` bounds `(PAD + 240, BODY_END - CHIP_H, 88, CHIP_H)` and its hit in `shelf_at` (or a sibling). Extend the existing shelf no-overlap test to include it with Next and Undo. layout.rs has a no-growth ceiling: expect a few lines; say so in the report if a raise is needed.
- `src/graphics/tab_art.rs`: draw the chip in `shelf_tools`; the hover preview tones in `shelf_row` (a flag on the scene, like `shelf_hover`); the shot name split.
- `src/host/shots.rs` + `src/shot_os.rs`: arm from the chip like a capsule press; Shift+capsule = all; build the file ghost beside the screenshot one; after `DoDragDrop` returns DROP, queue the notice through the same path as "Shelf full". Hold interaction ownership for the drag's length.
- The Shelf part of README (if it mentions Shift+drag) changes in the same commit.

## Open questions (recommendation first)

**Chief answer (owner asleep, 2026-12-14):** take all seven recommendations.

1. **Chip colour: neutral or Lamp?** Recommend neutral. Lamp is for the one primary action; dragging out is a delivery, and a lit chip would sit next to the Lamp rail dot and pull the eye off the files.
2. **Count wording when screenshots are present** (`Drag all 5` while 6 capsules exist)? Recommend keep `Drag all 5`: the hover preview fades the screenshot before the press, and the notice after the drop says what stayed. `Drag 5 files` is the fallback if the live check shows confusion.
3. **Notch during the drag: hold open or close?** Recommend hold open (the drag owns the notch until it ends), so the dimmed capsules confirm what left. Closing mid-drag animates under the pointer and hides that.
4. **Check paths for missing files at drag start?** Recommend no: it can block the UI thread on network paths. Keep "missing" = already marked.
5. **Keep Shift+drag?** Recommend yes, as take-all, unadvertised. It costs one branch and matches the chip.
6. **Ghost label text vs shapes only?** Recommend label (`5 files`, the file name for one). Fall back to shapes only if the text path is heavy.
7. **Live check before scoring:** drag all into Explorer, Outlook web and a chat app on the second monitor; capture rest, hover and the notice in Classic, Light and glass with `run-capture.ps1`. All drop-target behaviour is UNVERIFIED until then.
