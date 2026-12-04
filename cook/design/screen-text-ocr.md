# Copy text from the screen

Design handoff, 2026-12-01. Authority: AGENTS.md, cook/brand/BRAND.md. Offline, `Windows.Media.Ocr`.

## What the user sees
1. Trigger: a Quick links row `Copy text from screen` (right-click the dock's Windows button) and the opt-in hotkey `Ctrl+Alt+T` (a new row in the Settings shortcuts group, `Copy text from screen`).
2. The monitor under the pointer freezes: a still of it, dimmed to 55% with the body colour. Never the primary by default; always the monitor with the pointer.
3. The user drags a rectangle. Inside it the still is undimmed; the rectangle has soft corners (radius 14, anti-aliased, no 1 px outline, no accent). A small capsule pill at the top centre of that monitor reads `Drag over the text.` Esc or right-click cancels with no line.
4. On release OCR runs on a worker; the pill says `Reading.` (no spinner), then:

| outcome | pill (hold 3 s) | clipboard |
|---|---|---|
| text found | `Copied 42 words.` | the text |
| nothing found | `No text found.` | untouched |
| no OCR language | `Add a language in Windows.` | untouched |
| capture or engine error | `Couldn't read that.` | untouched |

A selection under 8 DIP square does nothing. Motion: the pill uses `slide`, the dim fades in with `settle` (260 ms); nothing else moves.

## Where the result goes
Only the clipboard, through the existing `clipboard_os::write`. Nothing is saved to disk: not the still, not the text, not a log (AGENTS.md). The still lives in RAM until the overlay closes and is dropped on every exit path. ROQA's clipboard list records the copy in RAM like any other copy.

## Build notes
- Capture: one `BitBlt` of the monitor rect into a DIB on the UI thread, taken before the overlay shows so the overlay is never in the shot. New `src/ocr.rs`: `OcrEngine::TryCreateFromUserProfileLanguages`, `SoftwareBitmap` from the pixel buffer, run on a worker, result posted to the host. Add `Media_Ocr`, `Graphics_Imaging`, `Storage_Streams` features in `Cargo.toml`; the exe grows, which is allowed: report the byte delta.
- Overlay: a `NativeWindow::present` per-pixel alpha window over that monitor, created on trigger, destroyed on close. The Quick-links path passes its originating surface as owner (anchored interactions rule); the hotkey path has nothing to anchor. Never a window region.
- Hotkey: `src/hotkeys.rs` (`COUNT`, `KEYS`, `LETTERS`, the AltGr check), row in `src/settings_window/routes.rs`; menu row in `src/dock_menu.rs` quick links.
- Event-driven: no timer; the drag uses mouse messages; the only wait is the OCR worker's post.
- Tests: rectangle clamp, word count, cancel frees the still. Live check on the second monitor.
- Out of scope: translating, handwriting, a history of reads.
