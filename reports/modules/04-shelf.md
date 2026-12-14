# 04. Shelf | Collect files, then deliver them

## 1. Verdict

First fix the Copied-tab drag bug. A press on a copied-text row can pick up the hidden file or screenshot in the same slot and drag it into another app. That sends the wrong file without warning, so it beats any teaching or polish work. It is a one-line guard.
After that: let one drag take every file on the Shelf, not only the two on screen. Today the only multi-file drag is a hidden Shift gesture. Delivering a batch is what makes the Shelf worth having.

## 2. Audit claims checked

Static review of `7ff19c3` plus the uncommitted edits in the shared checkout. No build, no live test. VERIFIED means the code path exists. It does not mean a target app accepted the drop.

| Claim | Finding | Evidence |
|---|---|---|
| **Worker finding: the Copied tab can arm a hidden file or screenshot for dragging** | **VERIFIED, real bug.** On button-down, `shot_input` finds the Files entry under the pointer with `shelf_slot_at` and arms a drag. Neither function checks `self.shelf.copied`: `shelf_slot_at` checks only that the Shelf page is showing. Both views use the same 3 slots (`clipboard::VISIBLE = shelf::VISIBLE`). On the Copied view, a press on clip row N that moves 6+ px (96 dpi) starts an OS drag of Files entry N (or a kept screenshot) with Copy effect. The clip's own click never fires, because the drag loop takes the button-up. The click and right-click paths do check `copied`; only the drag path misses it. | `src/host/shots.rs:92-110`, `src/host.rs:3459-3466`, `src/clipboard.rs:9`, `src/host/notch_clicks.rs:753`, `src/host.rs:3528` |
| Empty view says "Drop a file here. It will wait." | VERIFIED. There is also an Add files disc. The empty Copied view says "Copy some text. It waits here." | `src/graphics/tab_art.rs:797`, `:803`, `:884` |
| File paths survive restart; screenshots are temporary | VERIFIED. `write_to` stores paths only and skips `shot` entries. Shots are held in memory (`Kept(Rc<Shot>)`) and lost on quit. Nothing on screen says so. | `src/shelf.rs:159-169`, `src/shelf.rs:43-44` |
| Row drag covers visible eligible files, not the whole collection | VERIFIED, and narrower than the audit says. A plain drag takes only the pressed file. Shift+drag takes the files on the current page, which is at most 2 (`VISIBLE - 1`). There is no way to drag all 12. Shift is not shown anywhere. | `src/shelf.rs:181-187`, `src/shelf.rs:175-178`, `src/host/shots.rs:100-104` |
| Screenshots silently left out of a batch | VERIFIED. `drag_paths` drops entries with `shot.is_some()` and entries marked Missing, with no message. | `src/shelf.rs:184` |
| Missing files are explained | PARTLY. A file is marked Missing only when the user opens it. A file deleted since then is not known to be missing and still goes into a drag as a dead path. | `src/shelf.rs:297-309`, `src/host.rs:3485-3519` |
| "Ambiguous trash icon" | WRONG. Remove is a cross (`Glyph::Close`) shown on hover, next to Share. The right-click menu already says "Remove from Shelf", and Undo is offered ("Removed from Shelf. Select Undo to restore."). | `src/graphics/tab_art.rs:2174`, `src/dock_menu.rs:267`, `src/host.rs:3562` |
| "Original stays in place" | VERIFIED by code. A file drag offers `DROPEFFECT_COPY` only and puts a plain `CF_HDROP`, so Explorer copies and never moves. There is no drag ghost image for files; screenshots do get one. | `src/shot_os.rs:365-374`, `src/shot_os.rs:318` |
| Downloads and screenshot previews share a "Keep on Shelf" action | WRONG (absent for downloads). The download pill opens the file or selects it in its folder; it has no Shelf action. A screenshot can only be kept by dragging it from the pill onto the Shelf. | `src/downloads.rs:63-76`, `src/host/notices.rs:191-205`, `src/host/shots.rs:155-166` |
| Drag formats work in Explorer, webmail, chat | UNVERIFIED (needs a live test). Files: `CF_HDROP` only. Shots: DIB, PNG and FileDescriptor/FileContents. Browsers normally accept HDROP; no live proof. | `src/shot_os.rs:330-374` |
| (Not in audit) A drop larger than the cap loses items without saying so | VERIFIED. With a cap of 12, a 20-file drop adds the first 12, pushes out the 12 older items, and says only "Shelf full. Removed 12 older." The 8 skipped files are not mentioned. | `src/shelf.rs:225-246`, `src/host/preferences.rs:170-188` |
| (Not in audit) Dragging a file over the notch while Copied shows | VERIFIED, minor. The Shelf page opens but stays on Copied until the drop lands, then switches to Files. | `src/host.rs:3399-3420`, `src/host/preferences.rs:171` |
| (Stale comment) "exposed to UI Automation" | The comment is wrong per AGENTS.md (no UIA). Fix the comment when the file is next touched. | `src/shelf.rs:174` |

## 3. Market notes

- **Dropover (macOS)** ([App Store](https://apps.apple.com/app/dropover/id1355679052)). Opens a shelf by shaking the pointer or holding Shift mid-drag, and makes several shelves. You drag the whole stack out at once. Pro adds cloud upload and watched folders. ROQA idea to take: the whole stack drags as one item.
- **Yoink (macOS)** ([eternalstorms](https://eternalstorms.at/yoink/mac), [MacStories](https://www.macstories.net/reviews/yoink-is-the-macos-shelf-utility-i-want-on-ios-too/)). The shelf slides out at the screen edge during a drag. Items can be stacked and dragged as a group, and there is Share and Quick Look. Same lesson: a group drag is the core move.
- **Windows: Dropshelf, Traydex, SDrop** ([AlternativeTo](https://alternativeto.net/software/dropshelf-windows-)). Each is a separate floating shelf window that opens on a shake or on drag start. ROQA's difference: the shelf is already in the notch, where the pointer goes on a drag. It needs no extra window or gesture.
- Where ROQA can differ: keep references, not copies (it already does). Be honest about what survives a restart. Do batch delivery in one gesture without a second window.

## 4. Ranked proposals

None of these adds a thread, timer or dependency. They run only on input. Size figures are release-exe guesses.

**1. Guard drag arming on the Copied view (bug). H / S / non-UI / ~+0 B.**
- In `shot_input`'s `WM_LBUTTONDOWN`, find the entry only when `!self.shelf.copied`. The screenshot chip press (`on_chip`) still works. Better: put the guard in `shelf_slot_at`, the shared root, so every caller is safe. The click and menu paths already branch first, so moving the check there changes nothing for them.
- Touches: `src/host.rs:3464` (one condition). Add a regression test with the Copied view on, a Files entry in slot 0 and a press there: no `ShotPress` with files or a kept shot.
- Perf: none.

**2. Drag every file in one gesture. H / M / UI (small) / +0.5-1.5 KiB.**
- Today a plain drag takes one file and Shift+drag takes at most 2. Change: Shift+drag (or a drag from a new "all" handle; the designer decides) takes every eligible entry (`entries()`, not `visible()`). Kept screenshots are not files: say so with a notice after the drop, e.g. "Screenshots stay. Drag them alone." (5 words).
- Touches: `src/shelf.rs::drag_paths` (one new branch plus a test), `src/host/shots.rs:100-104`, and only if the designer adds a handle, `layout` and `tab_art`.
- Perf: one Vec of at most 12 paths per press.

**3. Say what lasts: mark screenshots "Until quit". M / S / UI (copy) / ~+200 B.**
- Use the existing secondary text line on a kept shot row, or the name "Screenshot 10:24 · until quit" (the designer picks one). File rows need nothing.
- Touches: `src/shelf.rs::add_shot` (the name) or `tab_art::shelf_row`.

**4. Teach the second half after the first drop. M / S / UI (copy) / ~+300 B.**
- Once only, after the first successful add (`greeting.kept` already tracks it), show the notice "Drag it out to attach." (5 words). `cook/design/first-use.md` already teaches drop and drag-out in the hello. **Check first whether the hello line already covers this.** If it does, drop this proposal.
- Touches: `src/host/preferences.rs:170-188`.

**5. Name skipped files when a drop is larger than the cap. L / S / copy / ~+150 B.**
- For a drop over the cap, say for example "Kept 12. Shelf holds 12." Uses `add_all`'s count against the input length.
- Touches: `src/host/preferences.rs:170-188`.

**6. "Keep on Shelf" on the download pill. M / M / UI / +1-2 KiB.**
- A second action on the download notice that calls `add_shelf_files(&[path])`. One file only; "3 files saved." points to a folder. Needs a footer action slot in the notice: see `reports/modules/` for module 05 (Attention) so the two don't collide. Recommend after 1-2.
- Touches: `src/host/notices.rs:191-205`, notice footer layout.

**Cut:** a private archive or copy of files (the audit agrees). A move effect for drags: copy-only is the safe promise. Several shelves.

## 5. First slice

Proposal 1 alone.
- Done when: (a) `shelf_slot_at` returns `None` while `self.shelf.copied` is true. (b) A unit or host test shows a press on a Copied row arms nothing when Files entries exist. (c) The screenshot chip drag still arms on the Copied view (the `on_chip` path is unchanged). (d) `scripts\verify.ps1` passes, with the exe byte delta reported. (e) A live check on the second monitor: on Copied, drag a clip row sideways; nothing drags and the clip click still works when the pointer does not move.

## 6. Design handoff

- **P2 batch drag** → `cook/design/shelf-batch-drag.md`. Choose: Shift (hidden) or a visible way to drag all, e.g. the count as a draggable capsule in the header. Show the count before the drag ("Drag all 5"). Add a ghost image for file drags (screenshots have one) or decide not to. Write the copy for omitted screenshots. Mock stills: rest, hover, mid-drag, and after a drop with an omitted screenshot.
- **P3 "Until quit"** → a short addendum to the same spec: where the mark goes, its ink (secondary, never the accent) and one still.
- **P4** is copy only; there is no designer work if the first-use hello already covers it.
- **P6** belongs to the Attention (05) notice-actions design. Do not design it here.

## 7. Owner decisions

1. Should one drag take every file on the Shelf, not only the two shown? **Recommend yes.**
2. Should the "take all" drag be visible (a "Drag all" capsule) or stay on Shift? **Recommend visible.** A hidden gesture teaches nothing.
3. Should screenshots say "Until quit"? **Recommend yes.** It is honest and costs little.
4. Should the download notice get "Keep on Shelf"? **Recommend later**, after the Attention notice work.

## 8. Decision log

- Shared root cause: plan-ceo-review asks "fix here or upstream". Took upstream: the guard goes in `shelf_slot_at`, not only in `shot_input`, so a future caller can't repeat the bug.
- plan-ceo-review on the audit's ranking: put the bug above teaching. Raised batch drag above the audit's "teach" item, because the cut-off drag limits delivery more than missing copy does. Dropped the audit's trash-icon change: no trash icon exists.
- plan-eng-review: no new thread, timer or format. Kept `CF_HDROP` + Copy-only; rejected adding a Shell IDList format until a live test shows a target that fails.
- plan-design-review: no new accent use. Batch handle and "Until quit" are left to the designer under BRAND.md (capsule grammar, secondary ink, ≤7 words).
- Spacing and first-run teaching excluded per brief (`notch-spacing.md`, `spacing-system.md`, `first-use.md`).
- Did not run ROQA, builds or captures (brief). All drag-target claims stay UNVERIFIED until a live test.
