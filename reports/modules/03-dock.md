# 03. Dock | Find app → right window

## 1. Verdict

Make a second click on a focused app with several windows open that app's window list. Today it moves to the "next" window in window-handle order.
Users cannot predict that order. The list already exists, shows titles and opens with a 400 ms hover. Make it the click result too.
Everything else is secondary: folders already "open as a group", and thumbnails and lists already exist.

## 2. Audit claims checked

Static review of `8d27829` plus uncommitted edits in the shared checkout. No live tests, no build. VERIFIED means the code path exists, not that Windows honored it.

| Claim (audit §3 or implied) | Finding | Evidence |
|---|---|---|
| Pins, groups, recent apps, desktop filter, thumbnails, lists and utility buttons share one strip | VERIFIED. Pins come first, then running groups. Pin folders fold into one tile. Up to 3 recently closed apps stay faded at the end. The "this desktop only" filter is off by default. About 20 button kinds share the tail. | `src/dock.rs:172`, `src/dock.rs:89`, `src/dock.rs:93`, `src/settings.rs:202`, `src/dock.rs:284` |
| One-window activation is direct | VERIFIED. One unfocused window: activate (restore if minimized). One focused window: minimize. No window: launch the pin. | `src/dock.rs:1018`, `src/dock.rs:1239` |
| Multi-window click goes to the right window | PARTLY WRONG. First click on an unfocused group picks its topmost window in z-order (sensible). Further clicks cycle by sorted `(identity, WindowKey)`, i.e. window-handle order. That order has no meaning to the user and does not match the preview list beyond its first row. | `src/dock.rs:1029`, `src/dock.rs:142`, `src/host/menus.rs:552`, `src/preview.rs:138` |
| An existing list with last-used marked | WRONG on "marked". The preview opens after 400 ms of hover. 1-3 windows: thumbnail strip. 4+ windows, or any failure: title list of up to 6 rows with scroll chevrons. The most recent window is rotated to the first slot but has no mark. The other rows keep handle order. | `src/preview.rs:34`, `src/preview.rs:199`, `src/preview/group.rs:39`, `src/preview/group.rs:64` |
| Stable rows while open | VERIFIED, by spec. Order and layout freeze at open. A closed window leaves an empty, inert slot. New windows join on the next hover. | `src/preview/group.rs:387`, `cook/design/grouped-dock-previews.md` |
| Display hint when needed | WRONG (absent). Every dock shows one shared item list covering all monitors. No row says which screen a window is on. `WindowRecord` has no monitor field. | `src/host.rs:2973`, `src/window_model.rs:18` |
| Thumbnails kept for distinct content | VERIFIED for 1-3 windows only. Live DWM thumbnails, never upscaled. | `src/preview/group.rs:299`, `src/preview.rs:261` |
| Close kept away from selection | WRONG. Close is a 32 DIP circle inside each tile or row (thumbnail top-right, or list-row right inset 2 DIP). Press and release must land on the same control, which limits slips. Close posts `WM_CLOSE` with no undo; the app may prompt. Right-click also offers Close or Close all windows. | `src/preview/group.rs:133`, `src/preview/group.rs:516`, `src/dock.rs:1185`, `src/dock_menu.rs:333` |
| Labels for ambiguous utility icons | No labels exist (owner rule, the code repeats it). Hover already opens a titled card for Quick, widgets, Limits, Moon, Volume and Brightness. No hover feedback: Start, Search, Task View, Desktop, Places, Tray, Battery, Settings and Hide. Hide is always present and one click hides the whole dock. | `src/host.rs:3203`, `src/host.rs:3182`, `src/host/menus.rs:776`, `src/dock.rs:307` |
| "Prototype Open group on existing folders" | WRONG premise: it exists. A click on a folder tile (or its menu's Open) activates each running member and launches each idle one. Hover lists the members. Weak spots: it activates each member's first window by handle order, not its recent one. Failures say "Windows couldn't open this app." without naming the app, and identical texts merge in the notice queue. | `src/host.rs:3055`, `src/host/menus.rs:1255`, `src/dock.rs:1008`, `src/dock.rs:1229`, `src/power.rs:404` |
| Keyboard reach | VERIFIED, partial. Opt-in Ctrl+Alt+1..9 runs the same click on slot N (cycles; a folder opens all). No keyboard window picker. Mouse wheel over a slot steps through windows. Middle click launches a new instance. | `src/host.rs:3334`, `src/host/menus.rs:594`, `src/host/menus.rs:804` |

**Counterexample to test first:** four Edge windows, two per screen. Click Edge: the topmost window comes forward. Click again: the window with the next handle number comes forward, maybe on the other screen. Click again: another. Nothing on screen says which comes next or how many remain.

## 3. Market notes

- **Windows 11 taskbar** ([Microsoft](https://support.microsoft.com/en-us/windows/customize-the-taskbar-in-windows-0657a50f-0cc7-dbfd-ae6b-05020b195b07)). Combined buttons show thumbnails on hover or click. Multi-monitor has "show my taskbar apps on: taskbar where window is open" ([guide](https://www.majorgeeks.com/content/page/show_taskbar_all_displays_11.html)). ROQA: borrow click-shows-windows. Per-screen filtering already exists in Windows; offer it only if the owner wants it (Owner decisions).
- **DockDoor (macOS, open source)** ([GitHub](https://github.com/ejbills/DockDoor)). Hover previews let you set the delay, the content shown and the click action, and add a searchable switcher. Its paid Pro adds folders that fan out and a dock on every display ([site](https://pro.dockdoor.net/)). ROQA's previews already match the free core. Do not chase its settings; make the default click right.
- **Winstep Nexus (Windows)** ([Winstep](https://winstep.net/nexus.asp)). It groups and filters running tasks. Per-monitor task lists are a paid feature. ROQA can differ by staying settings-light: show a screen hint only when windows actually span screens.
- **PowerToys Workspaces** ([Microsoft](https://learn.microsoft.com/en-us/windows/powertoys/workspaces)). It saves and relaunches whole layouts, and window reuse differs by app. ROQA folders already open a set of apps. Fix their window choice before considering layout saving.

## 4. Ranked proposals

Spacing is out of scope (`cook/design/spacing-system.md`). None of these adds a thread, idle timer, poll or dependency. Size figures are release-exe guesses.

**1. Second click opens the window list. H / M / reuses existing UI / +0.5-1.5 KiB.**
- What changes: when the clicked group has 2+ windows and one of them is in front, show the existing preview panel now, with no 400 ms wait, instead of `Action::Activate(next)`.
- Unchanged: a first click on an unfocused group still brings its most recent window. One focused window still minimizes. Wheel stepping and Ctrl+Alt+N cycling stay (no dock anchor, so the hotkey keeps cycling).
- Touches: `src/dock.rs` (`action` returns a new "show list" outcome), `src/host/menus.rs::run_pin`, `src/host.rs` preview open path (about :2515), and `src/preview.rs::Intent`. `Intent` must accept an immediate show and must not treat the click as "stay quiet until the pointer changes slot" (`src/preview.rs` test at :418).
- Perf: one z-order walk per click; already done today for background clicks. Frames only while the panel shows.
- Risks: a click-shown panel must close on the next dock click, on Escape-less dismissal paths and on pointer leave, like hover. Test click-shown then leave, then return. Test against the `interaction_owners` rules.

**2. Folders open each member's recent window and name failures. M / S / copy-only / about +200 B.**
- What changes: in `open_member`, pick `preview::first_window(&member.windows)` instead of `windows.first()`. On failure, say "Couldn't open {name}." (7 words or fewer, no exclamation) so two failures stay separate in the queue.
- Touches: `src/dock.rs:1008`, `src/host.rs:3088` (`open_member`), `src/dock.rs:1229`, tests at `src/dock.rs:1471`.
- Perf: one z-order walk per running member, on click only.

**3. Screen hint only when a group spans screens. M / M / UI / +1-3 KiB.**
- What changes: at panel open, call `MonitorFromWindow` once per listed window. Only if they differ, mark rows on another screen than the clicked dock (for example a dimmed "Other screen" caption, or ordering this screen first).
- Touches: `src/preview/group.rs::show`/`repaint`, `src/preview.rs::Popup::show`.
- Perf: N cheap calls at open, none while idle.
- Owner choice (Reopens nothing): a "this screen's windows only" dock filter like Windows' option. Recommend not now (priority 2: no option nobody asked for).

**4. Mark the window a click would bring. L / S / UI / +0.3 KiB.** The first row is already the most recent window. Marking it with the selected-indicator accent (allowed by the brand) helps only if tests show people miss the order. Recommend: defer until proposal 1 is tested.

**5. Move Close out of the activation target. L-M / S / UI / +0.5 KiB.** For example: show the row's close only on that row's hover, or widen the gap. Press/release matching already blocks most slips. Recommend: measure accidental closes in the audit's test before changing.

**6. Name the quiet utility buttons. M / S / UI / +1-2 KiB. `Reopens: The dock has no tooltips (2026-11-20).`** Show a short name capsule on deliberate hover only for buttons with no hover card (Start, Search, Task View, Desktop, Places, Tray, Battery, Settings, Hide). Recommend NO. Cheaper non-reopening fixes first: give Hide a confirm-free way back (already specced, `cook/design/hidden-way-back.md`) and check that Settings > Dock names each button beside its glyph.

**7. Keyboard window picker. M / L / UI / +3-6 KiB.** Ctrl+Alt+N on a multi-window app opens the list with arrow keys and Enter. Defer: it needs focus handling on an overlay, which ROQA avoids today.

**Cut:** "Prototype Open group" (it exists). Layout saving (PowerToys owns it). A new picker (the list already serves).

## 5. First slice

Proposal 2 is a test-only-sized warm-up; proposal 1 is the slice that matters. Ship 1 first if one worker:

Done when:
- A unit test in `src/dock.rs`: `action` on a group of 3 with the foreground in the group returns the new list outcome. One window still returns `Minimize`. An unfocused group still returns `Activate(recent)`.
- A test in `src/preview.rs`: an immediate show after a click is not swallowed by `Intent`. Leaving the slot closes it after the existing 250 ms grace.
- The hotkey path (`HWND::default()`) still cycles. Covered by a test or by an explicit branch on `hwnd.is_invalid()`.
- `scripts\verify.ps1` passes; exe byte delta reported.
- A second-monitor live check (`run.ps1 start -Test`): 4 Notepad windows. Click 1 focuses the recent one. Click 2 shows the list. Clicking a row activates it. Wheel still steps.

## 6. Design handoff

- **P1 (click-shown list):** no new visuals. The designer confirms in `cook/design/click-window-list.md`: the same panel, placement and motion as hover; whether a click-shown panel holds longer than a hover one; and what a third click on the slot does (recommend: close the panel). One still each: list (4 windows) and strip (3).
- **P3 (screen hint):** spec `cook/design/preview-screen-hint.md`. Decide caption text versus ordering versus a glyph. It must not use the accent (not on the brand's accent list). Text such as "Other screen" in sentence case. Stills: strip and list, both screens, Classic and Light.
- **P4/P5:** only if tests call for them; same spec family as `cook/design/unified-dock-previews.md`.
- **P6:** only if the owner reopens the rule. A capsule name chip per `BRAND.md` §2/§7, plus hover-delay and voice rules.

## 7. Owner decisions

Approved 2026-12-14: follow all five recommendations. Show the window picker when clicking an already active multi-window app, name failed folder launches, and hint at windows on other screens. Keep all screens visible in the picker. No screen filter, new setting or tooltips. Design before implementation.

1. Should a second click on a busy app show its windows instead of jumping to an unpredictable one? **Recommend yes.**
2. Should folders name the app that failed to open ("Couldn't open Notes.")? **Recommend yes.**
3. When an app's windows are on two screens, should the list say which are on the other screen? **Recommend yes, hint only, no new setting.**
4. Should each dock show only windows on its own screen, like Windows can? **Recommend no for now.** It adds a setting and hides windows people may look for.
5. Reopen "no tooltips" for buttons that show nothing on hover? **Recommend no.** Fix the Hide button's way back first.

## 8. Decision log (auto-decided)

- CEO review mode: SELECTIVE EXPANSION. Kept the audit's journey and cut its "Open group" prototype, because the feature exists.
- Reordered the audit: click behavior first. The audit assumed the list was the problem; the code shows the click path is.
- Did not propose MRU-ordered cycling: re-sorting on each click ping-pongs between the two most recent windows. Showing the list avoids that.
- Eng review: reuse `preview::Popup` and `first_window`; no new module, no worker, no timer beyond the existing preview deadline.
- Design review: P1 needs a confirmation note only (no new UI). P3 needs a real spec. P6 is parked behind a rule.
- Market search: standard mode, three queries. The Windows click/Ctrl+click details come from general documentation and were not re-checked live.
- Not run: ROQA, builds and captures (other workers own the second monitor).
