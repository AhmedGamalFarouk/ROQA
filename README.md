<div align="center">
  <img src="assets/icon.svg" width="72" height="72" alt="ROQA Logo">
  <h1>ROQA</h1>
  <p><strong>A fast, lightweight native Windows 11 dock and dynamic notch island built in Rust.</strong></p>
  <p>Pure Win32 &bull; DirectComposition &bull; Direct2D &bull; 0% WebView &bull; Single ~2.2 MB Binary</p>
</div>

---

## Overview

**ROQA** is a native desktop shell companion for Windows 11 written in Rust. It pairs a top dynamic notch island with a bottom application dock using pure Win32 windowing and DirectComposition/Direct2D rendering, with no WebView or runtime bloat.

- **Single-Binary Footprint:** Compiles to a self-contained ~2.2 MB executable (`lto = "fat"`, `panic = "abort"`, stripped debug info).
- **Hardware-Accelerated Rendering:** Sub-pixel Direct2D, DirectWrite, and WIC rendering via DirectComposition with three shared motion curves (`settle`, `pop`, `slide`) in `src/motion.rs` that tick frames only while animating.
- **Event-Driven Single UI Thread:** Runs on one host UI thread (`src/host.rs`) with zero keyboard hooks and no idle polling—waking on Windows shell events, device/audio callbacks, and explicit deadlines. The one exception is opt-in: **System readings** (off by default) put CPU, RAM and network beside the closed pill's clock and read them every 2 seconds, only while that pill shows.
- **Multi-Monitor & DPI-Native:** Per-Monitor V2 DPI awareness, per-display enable/disable toggles, automatic full-screen suppression (or a slim notch strip that grows on hover), and optional exclusion from screen sharing and recordings.
- **Windows taskbar:** ROQA hides the taskbar on all displays by default, displays switched off included (Settings > General > Displays lists where ROQA is enabled and whether the taskbar is hidden). If you hide both the dock and notch or disconnect the last enabled display, your Windows taskbar returns. ROQA hides it again automatically when it can show on an enabled display. The switch stays on and excluded displays stay excluded. Turning the switch on asks **Keep this desktop?** in the Settings footer: Restore (or Escape) brings the taskbar back, and so does doing nothing for 15 seconds, locking the screen, closing Settings or losing its display; only Keep saves the change. Opening ROQA again while it runs opens Settings with **Show taskbar** in the footer. Turning the switch off or quitting restores your Windows auto-hide setting. ROQA hides nothing unless its crash watcher starts, and the watcher restores the taskbar if ROQA crashes or is ended.

---

## Features

### Dynamic Notch Island & Shelf
- **Interactive Top Capsule:** Displays time and date when collapsed, expanding on hover or click (configurable) with a **Mascot** (`eyes.rs`) that blinks, dozes, greets, and glances toward active timers or media.
- **Compact Status Pills & Notices:** Shows transient pills on the notch row for power state changes, Caps Lock and keyboard layout switches, live audio level bars during playback, Windows notification peeks, headphones connecting (name and battery) and running low (once at 15%), finished downloads (opt-in, watches your Downloads folder), and recent screenshots with drag-and-drop thumbnails (held in memory only).
- **Privacy Indicators:** Live microphone (orange) and camera (green) dots backed by Windows consent-store registry notifications, plus a muted-mic indicator you can click (or toggle via `Ctrl+Alt+M`) to mute/unmute both default recording devices (normal and calls); the pill names the mic.
- **Media Tab:** Full Windows GSMTC (`GlobalSystemMediaTransportControls`) integration with album art, track info, playback controls, scrubbable progress bar, volume slider, and output device switcher. Optional **Synced lyrics** (off by default) show the current line in the media pill and panel, from lrclib.net.
- **Weather Tab:** Real-time weather, temperature (`°C`/`°F`), hourly forecast (the page and the dock card say when rain starts in the hours shown, like `Rain from 4 pm`) and, behind the days button (a sun with an arrow), the next 4 days via Open-Meteo over `WinHTTP` (OS TLS), using either a manual city or opt-in Windows Geolocation.
- **Prayer Times Tab:** Local astronomical prayer times (`Fajr`, `Sunrise`, `Dhuhr`, `Asr`, `Maghrib`, `Isha`) supporting nine calculation methods (**Egyptian General Authority**, **Muslim World League**, **Umm al-Qura**, **ISNA**, **University of Karachi**, **Diyanet**, **Kuwait**, **Qatar**, **Tehran**; Umm al-Qura's Isha is 120 minutes after Maghrib in Ramadan), an **Asr time** choice (Standard or Hanafi, Standard by default), a Hijri date adjustment of up to two days either way (it moves the Hijri date everywhere), per-prayer minute shifts, per-prayer minute shifts (`-30` to `+30`), configurable heads-up leads, optional media auto-pause at prayer time, and custom audio alerts. **Ramadan mode** (Prayer settings: only in Ramadan, always or never) turns the sun arc into a fasting strip with Imsak (a set lead before Fajr) and Iftar (Maghrib), adds a Suhoor reminder and an optional Iftar sound, and keeps a per-day fasting tick (a day bit per Hijri year, never any text). On Fridays Dhuhr is named **Jumu'ah** everywhere, with an optional reminder before it (default 45 minutes) and a quiet Surah al-Kahf nudge half an hour after sunrise (Prayer settings > Friday). Optional silent **Sunnah** notices (Prayer settings > Sunnah): Tahajjud at the start of the last third of the night, Duha twenty minutes after sunrise, the evening before a Monday, Thursday or white-day (13 to 15 Hijri) fast, and Arafah and Eid notices (on by default) that follow the Hijri date. **Daily practice** (Prayer settings): a silent dhikr nudge five minutes after each prayer, and optional **prayer tracking** (off by default): tap a chip on the Prayer tab to mark that prayer done, or late after its window, with a "This week 28 of 35" line on the dock card; only seven days of ticks are kept, never any text. **Adhkar** (Prayer settings, all off by default): a quiet Morning adhkar notice twenty minutes after Fajr and an Evening adhkar notice twenty minutes after Asr (they replace the after-prayer nudge for those two prayers and need a place), and a **Random dhikr** setting (Off, 2, 4 or 6 a day, between 9 and 21, never within ten minutes of a prayer): an Arabic phrase with its meaning on the compact notice row, in Dubai (falling back to Simplified Arabic, Segoe UI or Tahoma). They never show over a full-screen app, during a call or on a locked session (a random one is dropped; a morning or evening one, and the Jumu'ah, fasting, Arafah and Eid notices, wait up to forty minutes, Jumu'ah only until Dhuhr, then show quietly), take no sound and no buttons, and a click on Morning or Evening opens a one-dhikr-at-a-time reading page with a count per dhikr (numbers only, a new count each day). **Sound for** (Prayer settings > Sound) gives each prayer its own sound or keeps the shared one, and a file named `takbeer-short.*` in the assets folder is listed as "Takbeer (short)".
- **Timer, Pomodoro & Water:** Quick presets or custom countdowns, Pomodoro cycles (focus, short break, long break, rounds), and optional hourly water-intake reminders.
- **File Shelf & Clipboard:** Drag-and-drop staging drawer for file and folder references (with Windows Share sheet support; **Drag all** takes every file out at once, and a kept screenshot stays until ROQA quits) alongside an in-memory list of recently copied text.
- **Verified Updates:** About checks GitHub once per run after 30 seconds, unless **Check for updates** is off. A newer signed release queues a notice; Update downloads it, and Restart replaces ROQA only after its ECDSA P-256 signature, size and SHA-256 pass. The download is deleted on cancel or quit. A folder ROQA cannot write to gets an **Open release page** action.

Update signatures use the release public key compiled into `src/update.rs`. The matching private key stays outside the repository at `%LOCALAPPDATA%\ROQA\keys\update-p256.key`; keep a separate offline backup. Sign each release with `scripts/sign-update.ps1 -KeyFile "$env:LOCALAPPDATA/ROQA/keys/update-p256.key" -Exe target/release/roqa.exe -Version <version>`, then upload `roqa.exe` and `roqa-update.txt` as release assets. Never commit the private key or replace it when preparing another release.

### Application Dock
- **Window Grouping & Pins:** Tracks open windows via out-of-context `SetWinEventHook` events, matching by AppUserModelID (falling back to executable path) with drag-and-drop pin reordering, custom app groups/folders, and up to three faded recently closed apps.
- **Live App Previews & Badges:** Hover any running app to inspect live window thumbnails or a scrollable window list with click-to-activate and standard `WM_CLOSE` buttons; optionally displays estimated notification badges inferred from window titles.
- **Dock Layout & Auto-Hide:** Switch between a floating capsule or bottom-edge attached bar, left-aligned or centered icons, icons that magnify under the pointer (on by default), current-virtual-desktop filtering, and auto-hide behind windows with configurable reveal and hide delays. In Dock → Layout, turn on **Reserve space for the dock** to keep maximized windows above it.
- **System Controls & Quick Links:** Optional **Start**, **Search**, **Task View**, **Show Desktop**, **Places** (drives and Recycle Bin), and **Hidden Icons** (`Tray`) buttons. Right-clicking the dock's Windows button opens ROQA quick links (Windows settings, Installed apps, System, Network, Power, File Explorer, Task Manager, **Copy text from screen**) while keeping left-click Start and `Win+X` native.
- **Command Center:** Capsule popover with Wi-Fi and Bluetooth toggles plus inline network/device lists, Airplane mode, mobile hotspot link, master volume (its disc mutes) and brightness, Windows power mode, Keep awake (a tap gives 1 hour, another until you stop it; a sun marks the closed pill while on), Lock, Sleep, and Light/Dark theme switch.
- **Dock Widgets & Popups:**
  - Choose which widgets appear on the dock (and the maximum shown): **Weather**, **Prayer**, **Calendar** (month view), **Water**, **System** (CPU, RAM, Disk, Network), and **Timer** (active countdown chip). Each tile's glyph carries its state: the real sky (a moon after sunset), a prayer sun that turns Lamp inside 15 minutes, the day on the calendar leaf, a glass that fills, a gauge, a ring that runs down. Hover or click for a card with one line of voice (a click after hover keeps the card open and never reads anything); the Calendar card shows Gregorian dates first with Hijri dates underneath by default (use the button below the grid to cycle between **Gregorian only**, **Hijri only** and **Both dates**; Settings > Notch > Tabs and tiles > Calendar dates also offers Hijri first), picks a day (or two for a range) and says how far it is (or its Hijri date), shows that day's forecast from tomorrow to four days ahead, lists its reminders and sets one for it, with optional ISO week numbers (off by default); the Water card shows the live glass with the count, the progress and the next reminder, adds a glass and undoes one, the Timer card pauses and extends and closes itself when the timer ends. A stale Weather card keeps its last data, says how old it is and offers **Refresh**; Weather and Prayer cards without a city offer **Set city**, and a failed lookup offers **Refresh** (one read, with a 30 second cooldown). The tile reads a dimmed `--` and the card drops its rain, heat or cold line after six hours without a refresh, and a dock Weather tile asks for nothing while you are away, hovering its card included. A tile that no shown dock has room for asks for nothing at all. **Group widgets** (Settings > Widgets, off by default; it also turns on by itself while the app icons need scrolling) puts Weather, Prayer, Calendar, Water and System behind one button. Hover to open its strip or card. For click-only opening, choose **Settings > Widgets > Group opens on > Click**. This applies to automatic groups too. The Timer keeps its own tile. The card and the notch Weather page list only the forecast hours still ahead, by their real start in the city's own time zone, and never shows the old city's forecast under a new place. After six hours the notch Weather page dims its last reading, says how old it is and hides that day's high and low; with no network its footer reads `offline` with the report's age.
  - **Moon Phase** popup and **Volume** / **Brightness** dock buttons (master + per-app audio mixer and output switcher; per-monitor DDC/CI brightness, and the laptop's built-in screen).
  - **Device Batteries:** Event-driven battery list for connected paired wireless and receiver devices exposing `System.Devices.BatteryLife` (no polling; USB receivers that hide individual peripheral identities cannot report per-device levels unless exposed by their drivers).

### Coding Agent Integration
- **Agent Status & Prompts:** Opt-in **Agent status** hooks (installed with user confirmation and automatic timestamped backups) for **Claude Code**, **Codex**, **Gemini CLI**, **Antigravity**, **Cursor**, **Copilot CLI**, and **opencode**—plus interactive **Allow / Deny** prompts in the notch for Claude Code permission questions. Pills and questions name the project folder the agent runs in ("Claude needs you in roqa"), and each project keeps its own status. **Add all** adds only the status hooks; the questions hook is added on its own.
- **AI Plan Limits:** Opt-in **Limits** dock button showing usage and reset windows for Claude, Codex, and Antigravity.

### Personalization & Shortcuts
- **Settings Search:** Press `Ctrl+F` in Settings to search and jump directly to any control without changing its value.
- **Seven Themes:** *Classic (black)*, *Light*, *Midnight*, *Ember*, *Moss*, *Frosted tint*, and *Liquid glass* (baked sheen and rim without live blur), paired with the warm Lamp accent (`#FFB454`, or `#9A5200` on Light) or optional **Match Windows accent colour**.
- **Opt-In Global Shortcuts (`Ctrl+Alt`):** `Ctrl+Alt+N` (toggle notch), `Ctrl+Alt+1..9` (dock apps), `Ctrl+Alt+D` (hide/show dock), `Ctrl+Alt+B` (hidden icons), `Ctrl+Alt+M` (mute microphone), and `Ctrl+Alt+T` (copy text from screen). With the notch shortcut on, `Ctrl+Alt+N` also hands the open notch the keyboard: arrows move between pages and controls, Tab steps through a page, Enter or Space presses, and Esc goes back (a second Esc closes it and returns focus to your app).
- **Click-through key:** Hold Alt (or Ctrl or Shift, your choice in Settings > General) and the dock and notch fade and let clicks fall through to the window behind them. It reads only that one modifier through Windows raw input, with no hook and no timer, and only while something shows.
- **Copy text from screen:** From the dock's quick links or `Ctrl+Alt+T`, the monitor under the pointer freezes and dims; drag over text and Windows' offline OCR (`Windows.Media.Ocr`) puts it on the clipboard. The picture and the text stay in memory and are never written to disk.

- **Dhikr tab:** An optional notch page (Settings > Notch > Tabs and tiles > Dhikr tab, off by default): a tasbih counter with one bead to tap, four phrases (SubhanAllah 33, Alhamdulillah 33, Allahu akbar 34, Free) and Reset. Only the phrase and the count are kept, never any history. While the prayers say it is the time (Fajr to Dhuhr, Asr to Isha) a Morning or Evening adhkar capsule beside Reset opens the reading page; without a place it shows the Prayer tab's "set a city" message and action instead.
- **Today page:** An optional notch page (Settings > Notch > Tabs and tiles > Today tab) with three tiles: water with a `+1` button, the date with the Hijri date (the same Calendar dates setting says which comes first), and CPU, memory and disk meters that are read only while the page is open.
- **Notch page order:** Settings > Notch > Tabs and tiles moves an enabled page earlier or later. Hidden pages keep their saved slots; the active page keeps its identity.
- **Notice dismissal and text contrast:** Protect notice dismissal keeps compact notifications and reminders closed to automatic hovering for 1.8 seconds, then uses Hover wait. Clicking the original glance still opens it. Improve text contrast corrects enabled text on its surface, with neutral text backing where glass needs it. Both switches default on; disabled controls and Windows high contrast keep their own roles.
- **Settings and pins backups:** Settings > About exports a `.roqa-backup` file or reviews one before importing. Review shows changed preferences, full paths, pins, folder members and hidden apps. Display choices, startup, diagnostics, tool permissions, System readings, lyrics and update checks stay local; Shelf entries, copied text, notices, timers and other live content are excluded. Undo survives closing Settings, keeps later edits, and lasts until ROQA quits. Undo or Keep changes releases the import before another can begin. Reset settings keeps pins, display choices, the hidden taskbar and Start with Windows.
- **First steps:** A genuinely new profile gets a short hello on the notch after ROQA first paints: open the notch, drop a file on the Shelf (or try a timer), then drag it into another app, and right-click for Settings or Quit. Each line waits for you; a click on it finishes that line, and **Skip** ends the hello. **About › Replay the hello** plays it again once Settings closes.

---

## Architecture & Stack

| Component | Implementation |
|---|---|
| **Language** | Rust 2024 edition (`1.91+`) |
| **Graphics** | Direct2D 1.1, DirectWrite, WIC, DirectComposition (`windows` crate) |
| **Windowing & Events** | Pure Win32 (`CreateWindowExW`, `SetWinEventHook`, `RegisterHotKey`) |
| **Media & Devices** | WinRT GSMTC, `Geolocator`, `Devices.Radios`, `DeviceWatcher`, DDC/CI |
| **Audio** | Windows Core Audio (`IMMDeviceEnumerator`, `IAudioEndpointVolume`, `IAudioSessionManager2`) |
| **Networking** | Windows WinHTTP (`winhttp.dll`) with OS-managed TLS |
| **Persistence** | One atomic `key=value` file at `%LOCALAPPDATA%\ROQA\store.roqa` (clipboard history, notifications, and screenshots stay in memory only) |

---

## Footprint

Measured on this project's Windows 11 PC with the release build, one monitor showing the dock and notch, idle for about a minute (2026-12-01):

| Measure | Value |
|---|---|
| Executable | 2,257,920 bytes (about 2.2 MB) |
| Private memory | about 16 MB (the 70 MB working set counts Windows DLL pages shared with other programs) |
| Threads | 12 (ROQA's own, the GPU driver and the Windows thread pool) |
| CPU at idle | 0 ms over 20 seconds (it waits on events; frames run only while something animates) |

These move with your monitors, widgets and drivers. `./scripts/measure-idle.ps1` samples them on your machine.

**What goes online:** the weather feed (the Weather tab or dock tile, and a Prayer tile or tab that needs your place), and only when you set a city or turn on **Detect automatically**. It asks `api.open-meteo.com` (and `geocoding-api.open-meteo.com` for a typed city) for a forecast through Windows' own WinHTTP and TLS, sending that city or location and nothing else. With **Synced lyrics** on, each new track's title, artist, album and length go to `lrclib.net` once (with your IP address, like any request); the lines stay in memory for that track and the last three, and are dropped when the switch is turned off. With **Check for updates** on (the default), GitHub receives one request for the latest signed manifest per run, plus your IP address and the ROQA version in the User-Agent. The executable downloads only after you choose Update. Its temporary file stays beside ROQA until Restart, cancel or quit; manifests and check results are not saved. There is no telemetry and no account. The opt-in Limits page runs your own `codex` or `agy` tools on your machine; those tools make their own connections. Everything else, including text read from the screen, the clipboard list, notices and screenshots, stays in memory.

---

## Building & Running

### Prerequisites
- **OS:** Windows 11 x64 (Build 22000+)
- **Toolchain:** Visual Studio 2022 C++ Build Tools with Windows 10/11 SDK

### Setup & Commands
ROQA uses PowerShell wrappers around a project-local Rust toolchain in `.tools/` so your global `PATH` stays untouched:

```powershell
# 1. Install the pinned local Rust 1.91.1 toolchain and components
./scripts/bootstrap.ps1

# 2. Run formatting, Clippy (-D warnings), unit tests, line-limit checks, and release build
./scripts/verify.ps1

# 3. Build and launch ROQA
./scripts/run.ps1 start

# Or launch a live test on a non-primary monitor with an isolated profile
./scripts/run.ps1 start -Test
```

To run Cargo directly with the pinned toolchain:

```powershell
./scripts/cargo.ps1 check --all-targets
./scripts/cargo.ps1 test --locked
./scripts/cargo.ps1 clippy --locked --all-targets -- -D warnings
```

---

## Tray Menu & CLI Controls

While running, ROQA places an icon in the Windows notification area (right-click for **Settings**, **Hide/Show dock and notch**, **Restart ROQA**, and **Quit ROQA**).

You can also control a running instance from the command line:

```powershell
# Surface & window controls
roqa --show-notch
roqa --hide-notch
roqa --show-dock
roqa --hide-dock
roqa --show-settings
roqa --quit

# Notch pills & agent reports
roqa progress <name> <0-100|done>
roqa notify "Build done"
roqa agent <name> <working|needs|done>
roqa agent ask <name>

# Diagnostics (when starting ROQA fresh)
roqa --diagnostics <output-path>
```

The `run.ps1` wrapper supports `start`, `quit`, `show-notch`, `hide-notch`, `show-dock`, `hide-dock`, and `show-settings`.

---

## Verification & Testing

```powershell
# Full verification gate (fmt, clippy, unit tests, release build, size report)
./scripts/verify.ps1

# Checks only (fmt, clippy, unit tests)
./scripts/check.ps1

# Native surface, DPI, and focus smoke test
./scripts/smoke.ps1

# Idle resource and paint/wake stability sampler
./scripts/measure-idle.ps1

# Window catalog event resilience test
./scripts/catalog-smoke.ps1
```

---

## Clean Removal

The easy way is **Settings > About > Remove ROQA**. It lists only what applies on your PC, then undoes agent hooks, stops starting with Windows, removes its own Start menu shortcut and shows the taskbar again. Your settings and pins stay unless you switch on deleting them. ROQA then quits and opens File Explorer with `roqa.exe` selected, for you to delete. If a step fails, ROQA keeps running and says which one.

From PowerShell instead:

```powershell
# Preview removal actions
./scripts/uninstall.ps1 -DryRun

# Stop ROQA gracefully and remove %LOCALAPPDATA%\ROQA
./scripts/uninstall.ps1 -PurgeData

# Stop ROQA gracefully while keeping saved settings and pins
./scripts/uninstall.ps1 -KeepData
```

`uninstall.ps1` shuts down ROQA cleanly, removes any `Start with Windows` Run entry, audits for leftover registry keys, scheduled tasks, or services, and checks whether any coding agent config files still reference `roqa` hooks (click **Undo** in ROQA's *Agents* settings before uninstalling if needed). It also removes `%AppData%\Microsoft\Windows\Start Menu\Programs\ROQA.lnk` when that shortcut points at a `roqa.exe`.
