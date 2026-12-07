# Council M3 (Opus 5.5): Dock UX, layout and flows

Scope: `src/dock.rs`, `src/dock_menu.rs`, `src/dock_tuck.rs`, `src/preview*`, `src/host/dock_widgets.rs`, `src/host/menus.rs`,
dock paths in `src/host.rs`, `src/quick.rs`, `src/pins.rs`, against `cook/design/{dock-control-grouping,dock-sliders,
unified-dock-previews,hidden-way-back}.md`, BRAND, RUBRIC and AGENTS.md hard rules. Evidence: code read by span; stills
`cook/stills/r21/{31-classic-dock,42-floating-folder-popover,44-floating-context-menu}.png` (HEAD 4165db4). No live run.
Read-only: no source changed.

## Score: 7.3 / 10

Strong: one capsule bar, one glyph style, accent only on the active-app underline, taskbar-true click model (focus, cycle,
minimize), drag to reorder that also pins a running app, folder drop on a slot's middle, faded recent apps that clip first,
held popups keep a tucked dock up, the full pin cap is said aloud ("Dock is full. Unpin one first.").
Weak: a crowded dock hides open apps with no sign, the same click opens or closes a popup depending on timing, one click on
a folder launches every app in it, and the right-click menu mixes destructive and setup rows with no order.

## Findings, most severe first

1. **A crowded dock silently hides open apps.** `fit_widgets` (`dock.rs:426-437`) sheds widget tiles only until one app
   slot fits; `visible_slots` (`dock.rs:726-729`) then clips the rest and `paint_slots` (`graphics.rs:1545`) draws only those,
   `hit_at` (`dock.rs:752`) ignores them. Failure: 1366 px laptop at 125% (about 1093 DIP), five readings on (Prayer alone is
   124 DIP), Quick, Volume, Brightness, Battery, chevron, cog, show-desktop: roughly 1010 DIP of buttons, so one or two app
   slots. A running app past that has no icon, no badge, no preview, and nothing says it is missing (Nielsen: visibility of
   system status; the dock's core job lost to glanceables). `dock-control-grouping.md` says "add no new fallback", so this
   needs the owner. *Smallest fix:* apps beat readings: fit to the item count, not 1 (`fit_widgets(width, dpi, slots)`,
   called at `host.rs:1827`, `host.rs:2706`, `host/dock_widgets.rs:146,169,288`). Tiles then come and go as apps open, which
   is a trade-off the owner should pick. An overflow slot is the alternative and needs a mock first.
2. **Hover then click closes Quick, Volume and Brightness.** These open on hover (`host.rs:3015-3031`) and are
   `toggles_on_press` (`host/menus.rs:1326-1328`): a press after the 400 ms glance closes the popup and swallows the release
   (`menus.rs:101-111`); a press before it opens the popup (`toggle_popup`, `menus.rs:745`). Same gesture, opposite result,
   decided by how long the pointer rested. Most people rest before clicking, so "click to open" usually closes. Widgets, Moon
   and Limits already do it right (`keeps_glance`). *Smallest fix:* add the three to `keeps_glance`, drop `toggles_on_press`
   and its swallow branch, and flip the test at `menus.rs:1410-1427`. Leave and Esc still close.
3. **One click on a folder launches every app in it.** `activate` (`host.rs:2894-2904`) runs `open_member` for each member;
   a 4-app folder starts 4 apps, with no undo. Every folder or stack users know (Start folders, macOS stacks) opens to pick
   one. The member list already exists and only appears after a 400 ms hover (`host.rs:3033-3040`). *Smallest fix:* a click
   on a folder shows that member list at once (`show_hover_popup(hwnd, Hit::Slot(slot))`); "Open together" stays in its
   right-click menu (`dock_menu.rs:271`). Owner decision, since it changes a shipped behaviour; README line 35 then changes.
4. **A running timer is the first tile shed.** `fit_widgets` walks `widgets` in reverse (`dock.rs:429`), and Timer is last in
   `Button::WIDGETS` (`dock.rs:313-320`). On a tight dock the live countdown goes first while static Weather and Calendar
   stay. The order is written in `dock-control-grouping.md`, so the owner decides. *Smallest fix:* shed in the order System,
   Water, Calendar, Weather, Prayer, Timer (an explicit array in `fit_widgets`); the reserved-width logic stays.
5. **App menu order mixes kinds and puts Close in the middle.** `dock_menu::items` (`dock_menu.rs:270-311`) builds: New
   instance, Open file location, Close window / Close all windows, Keep on top, Pin, Hide, Add to folder (still
   `44-floating-context-menu.png`). The destructive row sits between launch rows and dock-setup rows; a slip from "Open file
   location" closes the window. Platform menus end with Close. *Smallest fix:* reorder only: New instance, Open file location,
   Keep on top, Pin or Unpin, Add to folder, Remove from folder, Hide from dock, then Close window or Close all windows last.
   Update `actions_follow_what_the_slot_is` (`dock_menu.rs:1397`).
6. **No name anywhere for an icon.** Tooltips are banned (owner rule), and the right-click menu has no header, although
   `Spec::app` is filled (`menus.rs:813`, used only for the window title at `dock_menu.rs:668`). Glyph-only tiles with no hover
   popup (cog, Battery's outline, the chevron) and unfamiliar app icons have no way to learn their name. *Fix:* the menu's
   first row names the app (read-only, `Head`-style). UI change: mock first.
7. **Folder words disagree.** "Add to folder", "Remove from folder", "Open together", "Ungroup apps"
   (`dock_menu.rs:202-208`). Two nouns for one thing. *Smallest fix:* "Ungroup apps" -> "Split folder".
8. **Three buttons for overlapping controls.** Quick already holds a brightness row and volume (`host/levels.rs:205-232`);
   Volume and Brightness buttons (owner choice 2026-11-24, default off) repeat them for 88 DIP that finding 1 needs. Owner
   decision: keep, or fold into Quick. Folding is a UI change: mock first.
9. **The cog is always on every dock** (`dock.rs:303`, "Always present; no stored setting"). Settings is also in the dock's
   right-click app menu and the tray menu. 44 DIP per monitor; low. Owner decision whether it gets a switch.
10. **Places sits with Start and Search** (`dock.rs:454-463`). It is a destination list (Recycle Bin, drives), not a shell
   launcher; most docks keep the bin at the far end. Kept on purpose by `dock-control-grouping.md`; low, note only.

Checked, no defect: tuck delays (90/300/600 ms reveal, 400/1000/2500 ms leave, `dock_tuck.rs:36-46`) and held-popup keep-up;
preview 400 ms intent and transfer grace (`preview.rs:34`, tests); drag threshold 6 DIP and lost-release guard
(`host.rs:3668-3674`); pin cap notice; recent apps clip first; all copy at 7 words or fewer, no exclamation marks.

## Rearrangement spec (one Sonnet implementer, no new UI)

Read AGENTS.md and the rust-best-practices skill. No new setting, glyph, motion or copy beyond the strings named.
- R1 (no decision needed). `host/menus.rs`: Quick, Volume, Brightness join `keeps_glance`; remove `toggles_on_press`, its
  swallow branch in `hover_popup_message` and the `toggle_popup` arm (they go through `open_popup`). Tests: a hover-opened
  popup survives a click on its own button for all nine tiles; a click before the hover delay still opens it.
- R2 (no decision needed). `dock_menu.rs::items`: the order in finding 5; "Ungroup apps" -> "Split folder". Update tests.
- R3 (after owner yes). `host.rs::activate`: folder click opens the member list now; README line 35.
- R4 (after owner yes). `dock.rs::fit_widgets` takes the slot count; shed order System, Water, Calendar, Weather, Prayer,
  Timer; callers pass `dock_items.len()`; amend `cook/design/dock-control-grouping.md` in the same commit. Tests: with N
  items and a narrow room, every item is visible before any reading is kept; Timer is shed last.
Done when: `scripts\verify.ps1` passes; second-monitor check of R1 (hover, rest, click Quick: it stays open).

## Needs a design mock first (design-first rule)
- Overflow slot for apps that do not fit (alternative to R4).
- App-name header row in the slot menu (finding 6).
- Folding Volume and Brightness into Quick (finding 8).

## Out of module (listed only)
- `graphics.rs:1545` paint path shares finding 1's clip.
- `cook/design/dock-control-grouping.md` shed order and "no fallback" rule (R4), README line 35 (R3).
- Stills are from 4165db4: the single-window preview in `42-floating-folder-popover.png` predates
  `unified-dock-previews.md`; recapture before scoring visuals.
