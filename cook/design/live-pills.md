# Live pills: headphones and downloads

Design handoff, 2026-12-01. Authority: AGENTS.md, cook/brand/BRAND.md, `src/host/notices.rs`, `src/device_battery.rs`, `src/agent.rs`.

## What exists
- Device peek: `show_device` says `Drive connected.`, `Camera connected.`, `Speaker connected.` (a Bluetooth headset arrives as a speaker, so it already says the generic line).
- Script progress: `roqa.exe progress <name> <0-100|done>` shows `Build 42%` with an accent progress fill; `done` shows `Build done` briefly.
- The Bluetooth battery list in `device_battery.rs` already follows `DeviceWatcher` updates (no polling).

## 1. Headphones connected
Pill line: `Buds Pro connected.` or, when the battery is known, `Buds Pro connected. 80%.` (the percent is the device's own report; omit it rather than guess). The name is the device's friendly name, cut at 22 characters with an ellipsis; a blank name falls back to `Headphones connected.`
- Same hold as `DEVICE_NOTICE`; a short peek that stays under a full-screen app; queues behind a timer or prayer notice, never replaces it.
- Fires only on a change from not connected to connected after the first enumeration finished (start-up never announces what was already connected), and only for paired audio devices (headset or headphones class). Reconnect flaps are one pill (existing announce merge).
- Disconnect says nothing. The eyes do what any peek does (`Surprised`); no special mood.

## 2. Download finished
Pill line: `Report.pdf saved.` (file name, middle-cut at 24 characters). A burst merges to `3 files saved.` Click opens its folder with the file selected (the existing open-file-location action). The name lives in the notice only, never on disk.
- Source: a change notification on the user's Downloads folder (`ReadDirectoryChangesW`, overlapped, signalled through a thread-pool wait that posts to the host). Browser temp names (`.crdownload`, `.part`, `.tmp`, `.download`) are ignored until renamed to a final name. Hidden and system files are skipped.
- Opt-in switch in Settings, Notch, notices group: `Say when downloads finish`, default off, caption `Watches your Downloads folder.` Off means no handle is open.
- Tools that already report progress need nothing new: `roqa.exe progress Download done` gives `Download done`. The folder watch is only for browsers.

## Build notes
- `src/device_battery.rs` (container `Connected` flips; add the arrival edge and the audio-class filter), `src/host/notices.rs` (`show_device` and `announce`, `power::Extra::None`), `src/power.rs` (the queue), `src/native_window.rs` (a wake id beside `device_read`).
- New `src/downloads.rs` for the watcher.
- Event-driven only: no timer, no polling, no ROQA-owned thread for the folder (thread pool). Hidden with no notice: zero work. Copy: 7 words or fewer, period at the end.
- Tests: no pill at start-up, one pill per connect edge, temp file ignored until rename, burst merge, switch off closes the handle.
