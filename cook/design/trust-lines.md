# Trust lines

Design handoff, 2026-12-01. Authority: AGENTS.md, `cook/design/online-notes.md`, `src/taskbar.rs`, `src/settings_window/routes.rs`.

## What goes online: already done
`online-notes.md` is built: About has the `Online` card (`Only Weather and Limits go online. The rest stays on this PC.`), and the Weather, Prayer and Limits rows carry their own captions. Add nothing.

## Taskbar restore: true, with two limits
Read `src/taskbar.rs`. With `Hide Windows taskbar` on, ROQA saves the owner's auto-hide state and puts it back on quit, on sign-out, and when the setting is switched off (`restore`, `Drop`). After a crash or kill, a second process (`roqa.exe --taskbar <pid> <state>`) waits for ROQA to end and restores it.
Not guaranteed in two cases: the watcher failed to start (the code comment says so), or the PC lost power while the taskbar was hidden (auto-hide is a Windows setting that keeps its last written value). So the safe promise is the one that is always true.

## Line to add (one)
- Where: the caption of the `Hide Windows taskbar` row (currently empty).
- Copy: `Closing ROQA puts your taskbar back.` (6 words, period, no claim about crashes).
- To also promise it after a crash it would need: one retry of the watcher spawn, and a boolean `taskbar_hidden` saved in the store (a setting, so allowed) that start-up checks and undoes. Build that only if the owner wants the crash promise.

## Build notes
- `src/settings_window/routes.rs`, the `HIDE_TASKBAR` row: caption only. No logic, no new row.
- Keep the caption static (same on and off). Test: caption text, and a Settings search hit on `taskbar`.
