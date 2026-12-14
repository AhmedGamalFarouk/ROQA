# 11. Devices and system | Turn readings into decisions

## 1. Verdict

The audit asks for names and states. On a laptop the problem is bigger: **the built-in screen's brightness does not work at all.** Laptop panels are "deferred" (`src/brightness.rs:6`), so the Command Center row reads "Brightness unavailable" (`src/host/levels.rs:237`) on every laptop, the machines ROQA's battery features are built for.
Most important change: **make the laptop panel's brightness work on the existing brightness worker, then name every screen by its real name.** After that, Keep awake needs an end time: today it runs with no limit, keeps the screen on and shows nowhere outside the Command Center.

## 2. Audit claims checked

Static read of HEAD `0882090` plus the uncommitted edits in the shared checkout. Nothing was built or run.

| Claim | Finding | Evidence |
|---|---|---|
| Command Center, batteries, per-display brightness, meters and Keep awake give breadth | VERIFIED. Command Center: Wi-Fi, Bluetooth, Airplane, Hotspot, Keep awake, Theme, volume, brightness, power mode with battery, Lock, Sleep. Wireless batteries in a dock menu. Brightness popup with a row per monitor. CPU/memory/disk meters on Today and the System popup. | `src/host/command_center.rs:88-185`, `src/host/menus.rs:176-192`, `src/host/levels.rs:124-147`, `src/graphics/tab_art.rs:607-631`, `src/host/dock_widgets.rs:668-708` |
| Name the display beside brightness | WRONG today (the gap is real). Rows read "This screen" / "Screen 2". Settings calls the same monitors "Display 1 · Primary", so the two places disagree. The Command Center row is just "Brightness". | `src/host/levels.rs:134-138`, `src/settings_window/displays.rs:145`, `:199`, `src/host/levels.rs:235` |
| Explain unsupported displays instead of a slider that seems to work | PARTLY WRONG. An unsupported monitor already shows "Not supported" with no slider. Two real gaps: (a) laptop panels are always unsupported (WMI deferred); (b) a write is never confirmed: the worker ignores `SetMonitorBrightness`'s result and never reads back, so a monitor that answers reads but ignores writes shows a slider that moves and changes nothing. | `src/graphics/levels.rs:166`, `src/brightness.rs:6`, `:89-99`, `src/host/levels.rs:376-379` |
| Name the device beside connection status | PARTLY VERIFIED. The Wi-Fi tile shows the connected network's name once the list arrives (else "On"). The Bluetooth tile says only "On"/"Off", even with headphones connected; Windows' own tile shows the device name. Wired Ethernet is not shown anywhere. | `src/host/command_center.rs:102-125` |
| Distinguish pending, confirmed, unavailable, failed | PARTLY VERIFIED. Confirmed: radio tiles show the state read back after the flip. Failed: a Wi-Fi connect that does not join says "Couldn't connect." Unavailable: "Windows access unavailable". Gaps: no pending text while a Wi-Fi connect or radio flip runs; a flip Windows refuses (`RequestAccessAsync` not Allowed) and a refused power-mode change are silent (log only). | `src/quick.rs:156-166`, `:228-230`, `src/quick/networks.rs:326-333`, `src/dock_menu/command.rs:10` |
| Keep awake should self-expire with an end time and Stop | WRONG today (gap is real). One tap turns it on with no limit; it also forces the screen on (`ES_DISPLAY_REQUIRED`). It is not stored, so it ends when ROQA quits. It shows only as "On" in the Command Center tile: no pill mark, no end time. | `src/host/command_center.rs:141-147`, `:280-283`, `src/system_os.rs:174-186`, `src/host.rs:1495` |
| Offer a Windows route for unsupported actions | VERIFIED. Hotspot opens Settings; Airplane opens Settings when unreadable; network pages end with "More networks" / "Add a device". No route for an unsupported brightness row. | `src/host/command_center.rs:128-139`, `:59-64`, `:246-249` |
| Never show unknown battery as zero | VERIFIED for batteries. Wireless rows say "Unavailable"; a PC without a battery (flag 128 or 255) gets no battery text. Not for meters: the Today meters draw the same empty bar for unknown and for 0%. | `src/device_battery.rs:77`, `src/power.rs:93-96`, `src/graphics/tab_art.rs:621` |
| Test removing meters from the default Today composition | VERIFIED premise. Today is on by default and its third tile is CPU, memory and disk meters, read only while the page is open. | `src/tabs.rs:89`, `README.md:60`, `src/host/dock_widgets.rs:62-65` |
| (Not in audit) System readings exception | VERIFIED within the owner's rule: off by default, one host deadline every 2 s, only while the plain closed pill draws (media, notices, lock, open or slim notch stop it); first reading shows dashes, never a zero. | `src/host/sysbar_feed.rs:9-42`, `src/sysbar.rs:13`, `:250-267` |
| (Not in audit) Today and System popup sampling | Finding. While shown, each 1 s sample spawns a new short-lived thread (`roqa-system-reading`). Not idle, but a thread per second; and `cpu_times`/`net_bytes` exist twice (widgets and sysbar). | `src/widgets.rs:140-164`, `:194`, `:204`, `src/sysbar.rs:186`, `:222` |
| (Not in audit) Device low battery | ABSENT. Headset battery is announced only on connect ("Jabra connected. 80%."); nothing warns when it runs low. | `src/device_battery.rs:123-137`, `src/host/notices.rs:104` |

Performance today fits priority 1: brightness on one lazy worker with a bounded queue, radios and networks on short workers, device batteries from Windows watcher events, power from `PBT_APMPOWERSTATUSCHANGE`. No polling outside the owner-approved System readings.

## 3. Market notes

- **Twinkle Tray** (Windows brightness): external monitors over DDC/CI, laptop panels over WMI, names from Win32 DisplayConfig; when a path is missing the monitor drops out or loses its name ([wiki](https://github.com/xanderfrangos/twinkle-tray/wiki/Display-Detection-&-Support-Issues), [gHacks](https://www.ghacks.net/2022/07/12/twinkle-tray-control-brightness-of-multiple-monitors-on-windows/)). Lesson: laptop + external in one list, each with its real name, is the baseline users expect.
- **PowerToys Awake**: indefinite, timed (30 min, 1 h, 2 h presets) and "until" modes; "Keep screen on" is a separate switch, off by default ([Microsoft Learn](https://learn.microsoft.com/en-us/windows/powertoys/awake)). Lesson: timed is the norm, and keeping the screen on is opt-in. ROQA forces the screen on, indefinitely.
- **Windows 11 Quick Settings**: the Bluetooth tile is titled with the connected device's name, "Not connected" otherwise; the list shows battery for devices that report it ([Thurrott](https://www.thurrott.com/books/windows-11-field-guide/311804/quick-settings-24h2), [Pureinfotech](https://pureinfotech.com/windows-11-new-bluetooth-quick-settings/)). Lesson: ROQA's tile saying "On" is behind Windows itself.

Where ROQA can be different: it already watches device batteries and power by events at no idle cost, so it can warn once when headphones run low (Windows does not), and it can say when Keep awake ends right in the pill.

## 4. Ranked proposals

None adds a permanent thread, polling or an idle timer. Sizes are release-exe guesses.

**1. Laptop panel brightness. H / M / non-UI (the row starts working) / ~+3 KB (IOCTL) or ~+20 KB (WMI).**
- On the existing `roqa-brightness` worker: when DDC/CI finds nothing for a target, try the internal panel. Smallest path: `CreateFile("\\.\LCD")` + `IOCTL_VIDEO_QUERY_SUPPORTED_BRIGHTNESS` / `QUERY_DISPLAY_BRIGHTNESS` / `SET_DISPLAY_BRIGHTNESS` through the `DeviceIoControl` binding already in `system_os.rs`. Fallback if the live laptop test fails: WMI `WmiMonitorBrightness(Methods)` (what Twinkle Tray uses), which adds the `Win32_System_Wmi` feature and more bytes.
- Only the monitor that is the internal panel takes this path (DisplayConfig output technology `INTERNAL`/`DISPLAYPORT_EMBEDDED`, see P2), so an external screen never gets the laptop's level.
- Touches: `src/brightness.rs` (`read_raw`/`write_raw` gain the panel branch, tests for level mapping), `Cargo.toml` only if WMI. Perf: same worker, same queue, a job per drag step as today.
- Risk: some OEM drivers ignore the IOCTL; then the row stays "unavailable" as today, no worse.

**2. Real screen names, one naming everywhere. M / S / UI (strings) / ~+1.5 KB.**
- Read each monitor's friendly name once per topology change with `DisplayConfigGetDeviceInfo(GET_TARGET_NAME)` (feature `Win32_Devices_Display` is already on): "DELL U2723QE", "Built-in screen". Fall back to today's "Screen 2".
- Use it in the brightness popup rows, the Command Center row ("Brightness · DELL U2723QE" only with 2+ monitors) and the unsupported text ("DELL U2723QE has no brightness control"). Settings' "Display 1" stays (owner's monitor picker), but shows the name as its detail.
- After the last write of a drag settles, queue one read; if the monitor reports a different level, the slider snaps to it. That makes "confirmed" real at one DDC call per drag.
- Touches: `src/topology.rs` (name on `Monitor`), `src/host/levels.rs`, `src/brightness.rs` (read after write), `src/settings_window/displays.rs`.

**3. Keep awake with an end time. H / S / UI / ~+1.5 KB.**
- A tap turns it on for 1 hour; the tile reads "Until 3:40 pm"; another tap turns it off. A press and hold, or a second row, offers "Until I stop" (designer picks). The end is one host deadline, like a notice's end: not polling.
- Keep screen on: keep today's behaviour (screen on) since that is what users of "keep awake" in a dock usually want for reading and presentations; log it, owner may flip to system-only.
- While on, a small mark in the closed pill (reuse `Mark::Clock` style or a coffee-free "eye" glyph; designer decides) so it is never forgotten. Ends on quit as today; lock does not end it.
- Touches: `src/host/command_center.rs`, `src/host.rs` (end deadline next to `keep_awake`), the pill mark in `src/graphics`. Perf: one deadline while on, none while off.

**4. Bluetooth tile names the connected device. M / S / UI (string) / ~+400 B.**
- "Jabra Evolve2" (or "2 devices") instead of "On"; "Not connected" when on with nothing connected. Data already lives in `device_battery`'s watcher rows (connected, named); add a `connected_names()` reader, no new watcher.
- Touches: `src/device_battery.rs`, `src/host/command_center.rs:120-126`.

**5. Say pending and refused. M / S / UI (strings) / ~+600 B.**
- While a Wi-Fi connect runs, the row's detail reads "Connecting"; radio tiles read "Turning on" / "Turning off" until the worker answers. A flip Windows refused shows the existing pill line style: "Windows kept Bluetooth on". A refused power mode says "Power mode unchanged".
- Touches: `src/quick.rs` (return refused), `src/quick/networks.rs`, `src/host/command_center.rs`.

**6. Headphones low battery, once. M / S / UI (one quiet notice) / ~+800 B.**
- When a connected headset's reported battery crosses 15% downward, one peek "Jabra battery low 15%" (`Mark::Battery`), once per connection. Not over full screen. Data comes from the existing watcher events. Respects the shared-slot rule (queue, never replace).
- Touches: `src/device_battery.rs` (crossing test), `src/host/notices.rs`.

**7. One sampler for meters. L / S / non-UI / negative size.**
- The Today page and System popup spawn a thread every second; sysbar reads CPU and network on the host thread with no worker. Keep only the disk read off-thread (it can block on a sleeping drive), share one `cpu_times`/`net_bytes`. Deletes one copy of each.
- Touches: `src/widgets.rs`, `src/sysbar.rs`, `src/host/dock_widgets.rs`.

**8. Today: unknown meter is not a zero; question the meters. L / S / UI.**
- Draw "Measuring" or a dash for an unknown meter instead of an empty bar. Whether the Today tile should keep CPU/memory/disk at all is an owner taste call (Q4); I recommend keeping them, since they are read only while looked at and the owner asked for the System readings.

**Cut or defer:** Ethernet status in the Command Center (rarely the problem; Windows' network icon covers it), per-monitor "night light" or contrast (Twinkle Tray territory, size), Bluetooth connect/disconnect from the row (WinRT pairing APIs, size and flakiness; "Add a device" route exists), auto-dim on battery (a policy feature nobody asked for).

## 5. First slice

Proposal 1, laptop panel brightness via the IOCTL path.
Done when:
- On a laptop, the Command Center brightness row is a working slider; dragging changes the panel, and Windows' own brightness slider shows the same level after.
- The brightness popup lists the built-in screen with a working slider next to any external DDC/CI monitors; an external monitor's level never moves the panel and the reverse.
- On a desktop with no internal panel, behaviour is unchanged ("Not supported" for monitors without DDC/CI).
- If the IOCTL is refused on the test laptop, the row stays "Brightness unavailable" (no crash, no stuck "Reading"), and the report says so, which triggers the WMI fallback as a second slice.
- Tests: level mapping for the panel's supported-level table (nearest step), target routing (internal vs external).
- `verify.ps1` passes; byte delta reported. Live check on a laptop with an external monitor on the second monitor.

## 6. Design handoff

- **P2 names:** short note `cook/design/screen-names.md`: name source and cut length, "Built-in screen" wording, Command Center row with 1 vs 2+ monitors, unsupported line (7 words max, no exclamation). No stills needed.
- **P3 Keep awake:** `cook/design/keep-awake.md` plus stills on Classic and Light: tile off / "Until 3:40 pm" / until-I-stop; how the user picks the long mode (hold, second tap, or a small chooser); the closed-pill mark while on (one outline glyph, 20 px grid, stroke 1.75, Lamp only if it counts as an "active" icon, else ink). Respect `cook/design/spacing-system.md`; do not re-plan spacing.
- **P4, P5, P6:** strings only, fold into `cook/design/screen-names.md` as a "device lines" section: "Not connected", "2 devices", "Connecting", "Turning on", "Windows kept Bluetooth on", "Jabra battery low 15%".
- **P8:** a single still of the Today system tile with one unknown meter, in the same keep-awake file or skipped if the owner cuts the meters.

## 7. Owner decisions

1. Make the laptop screen's brightness work in the Command Center and brightness popup? **Recommend yes, first.** Today it says "unavailable" on every laptop.
2. Keep awake: on for 1 hour by default, with an "until I stop" option and a small mark in the pill? **Recommend yes.** Today it never ends by itself.
3. Should Keep awake also keep the screen on (today it does)? **Recommend keep it on**; PowerToys makes it a separate switch, but one switch is simpler here.
4. Keep the CPU, memory and disk meters on the Today page? **Recommend keep**, and show "Measuring" instead of an empty bar.
5. Warn once when headphones drop to 15% battery? **Recommend yes.** Windows does not.

## 8. Decision log (auto-decided, owner asleep)

- CEO review mode: selective expansion. Re-ranked the audit: a dead brightness row on laptops beats naming, because naming a control that does nothing is still broken.
- Laptop brightness: chose the IOCTL path before WMI (smallest, reuses the `DeviceIoControl` binding, no new crate feature); WMI only if the live laptop test fails. That the IOCTL works on current laptops is UNVERIFIED until the live test.
- Keep awake default length: 1 hour (PowerToys' middle preset); "until I stop" kept as an option because presentations and long downloads need it.
- Keep screen on: kept as today to avoid changing behaviour users rely on; logged as owner question 3.
- Bluetooth names: reuse the `device_battery` watcher, not a second Bluetooth enumeration.
- Meters: did not cut them; the audit's "test removal" is a taste call left to the owner (Q4).
- Did not re-propose Module 10 items (mic mute naming, headphone disconnect route line) or any spacing change.
- Eng review: no new thread (brightness, radios and networks reuse their workers); P3 adds one host deadline only while on; P7 removes a thread spawn per second while meters show. `layout.rs`/`host.rs` ceilings: P3 may add a few lines to `host.rs`; keep the logic in `host/command_center.rs` to avoid it.
- Design review: P2, P4, P5, P6 are strings on existing rows (one note file); P3 reshapes a tile and adds a pill mark, so it goes to the designer first.

## Owner answers (owner asleep, Chief auto-accepted 2026-12-14)
1 yes, laptop brightness first (small method; WMI fallback only if the small one fails on a real laptop). 2 yes, Keep awake lasts 1 hour with an "until I stop" option and a closed-notch mark (designer first). 3 keep screen on. 4 keep meters, show "Measuring" instead of an empty bar (designer). 5 yes, warn once at 15% headphone battery.
