# Keyboard in the notch

Status: spec. Designer: Opus 5.5 worker, 2026-12-15.
Source: `reports/modules/06-navigation-today.md` P6 (arrows across pages, name on focus, Esc closes), auto-accepted.
Hard rules kept: no Narrator, no UI Automation (owner 2026-11-19); no timer, no polling, no hook; ROQA ignores the Windows animation switch.
Stills: `cook/design/notch-keys/` (`keys-classic.png`, `keys-light.png`), from `cook/design/notch-extras-mocks.py`; drawn, not captured.

## How keys reach the notch

The notch never takes focus from a pointer: hovering or clicking it keeps the app you are typing in active (that stays).
Keys come in only one way: **Ctrl+Alt+N** (the existing "notch" shortcut in `hotkeys.rs`, off by default, set in Settings). When it opens the notch, ROQA makes the notch on the monitor of the foreground window (never the primary by assumption) the foreground window. A `WM_HOTKEY` hands ROQA the right to do that, so it works without tricks. Keys then arrive as ordinary `WM_KEYDOWN` on the notch window: no hook, no global arrow keys.
Leaving: Esc, Ctrl+Alt+N again, or the notch losing activation (`WM_ACTIVATE` inactive: the user clicked elsewhere). On Esc or the shortcut, the window that was in front before gets foreground back. All event-driven.

## Keys

| Key | On the rail | On a page control |
|---|---|---|
| Left / Right | previous / next page; stops at the ends (no wrap, the rail has a start and an end) | moves the volume or a seek bar 5% when one is focused; otherwise previous / next control |
| Tab / Shift+Tab | into the page: first control / last control | next / previous control in reading order; past the last, back to the rail |
| Down / Up | Down enters the page (first control) | next / previous control (same order as Tab) |
| Enter / Space | nothing (the page is already shown) | presses the control, exactly as a click (the same handler) |
| Esc | closes the notch, focus back to the earlier window | back to the rail (a second Esc closes) |
| Home / End | first / last page | nothing |

Held keys repeat at the Windows key-repeat rate (those are Windows' own `WM_KEYDOWN` repeats, not a ROQA timer). Enter and Space ignore repeats (one press, one action).

Control order per page: header action first (Weather days button, Shelf switch), then the page's controls left to right, top to bottom, using the hit boxes that already exist in `layout.rs` (one ordered list per page; nothing new to lay out):
- Media: cover (opens the player), previous, play/pause, next, mute, volume, output line (when shown, `media-output.md`), player chips, shuffle, repeat.
- Weather: days button, Refresh (message page only).
- Prayer: its chips. Timer: presets, mode chips, or Pause and Cancel while running, reminder rows. Shelf: switch, then items. Today: `+1`. Dhikr: bead, chips. Widgets: each tile.

## Focus look (one accent)

- **Ring:** a 1.75 stroke (the icon stroke) in Lamp (`#FFB454`; Light `#9A5200`), 2 outside the control, following its capsule (radius = the control's radius + 2). No glow, no fill change of its own.
- **Rail cell:** focus expands the cell exactly as hover does today (86 x 24 capsule, glyph + page name, rail 32 high), and adds the ring. That is how the name shows on focus (the report's ask), with the existing hover expansion, no new layout.
- **Play/pause** is already Lamp filled; its ring is the same Lamp 2 outside, so the 2 DIP body-colour gap separates them (`keys-*.png` frame 4).
- **Motion:** the ring moves with the focus instantly; the rail cell's expansion uses its existing `pop` curve. Frames only while that curve runs.
- **Pointer wins the look:** when the pointer moves over the notch the ring hides (the hover capsule shows instead); the focus position is kept and the next key shows the ring again where it was. No timeout.

Why Lamp: the brief asks for the one accent, and a keyboard focus ring is a selection indicator (on the accent list). Settings' own focus cue is an ink ring; see decision 1.

## States (see stills)

1. Ctrl+Alt+N opens the notch on the page it last showed; focus on that page's rail cell, name shown, ring on.
2. Right: next page slides in (`slide`), focus follows on the rail.
3. Tab: focus goes into the page, first control ringed (Weather's days button).
4. Media page, focus on play/pause.
5. Focus on the output line (when there are 2+ outputs).
6. Pointer over the notch: ring gone, hover look; a key brings the ring back.

Closed pill, hidden notch, full-screen strip and lock: Ctrl+Alt+N does what it does today; no focus is taken while hidden or under a full-screen app.

## Implementation

| File | Change |
|---|---|
| new `src/notch_keys.rs` | pure: `Focus { Rail(usize) | Page(usize) }`, `fn step(focus, key, page_len, rail_len) -> Step` (Move, Press, Adjust(±5), Close, BackToRail). Unit tests for every row of the key table. No Win32. |
| `src/host/notch_clicks.rs` | `fn page_targets(page) -> Vec<Target>`: the ordered list from the existing hit boxes; `Press` calls the same handler a click on that target calls. |
| `src/host/interactions.rs` | keys mode state (`Option<(notch hwnd, focus, previous foreground hwnd)>`), entered from the Ctrl+Alt+N path, left on Esc, shortcut or deactivation; the notch stays open while keys mode holds (one more owner in `interaction_owners`). |
| `src/host.rs` | `toggle_notch` (L3359): when opened by the shortcut, `SetForegroundWindow(notch)` and remember the previous foreground; on close give it back. Route the notch's `WM_KEYDOWN`/`WM_ACTIVATE` to the keys handler. Expect +10 to +15 lines; `host.rs` ceiling is 5,133: if this crosses it, raise it (owner allows a raise for a feature, say so in the report) or put the routing in `host/interactions.rs`. |
| `src/native_window.rs` | the notch class has `WS_EX_NOACTIVATE`; keep it (pointer clicks never activate). Check that `SetForegroundWindow` still activates it from the hotkey; if not, clear `WS_EX_NOACTIVATE` only for the keys-mode span and set it back on leave. |
| `src/graphics/tab_art.rs` (rail), `src/graphics/media.rs`, page art | draw the ring for the focused target (one helper: a stroked rounded rect at bounds + 2, Lamp, 1.75); the rail cell uses `rail.expansion = 1` for the focused index. |
| `src/layout.rs` | no change expected (targets reuse existing hit boxes). |
| Settings, `src/settings_window/routes.rs` | the Ctrl+Alt+N row caption: "Opens the notch. Arrow keys move." (6 words). |
| `README.md` | one line under shortcuts. |

Size: about +2 to +4 KB (report estimate). Performance: zero at idle; work only per key press.

## Owner decisions (recommendation first)

1. **Lamp focus ring in the notch** (recommended, per the brief: the one accent marks what is selected). Alternative: the ink ring Settings uses (neutral, never Lamp), so focus looks the same in both windows.
2. **Keys only via Ctrl+Alt+N** (recommended: a pointer never steals focus from your app). Alternative: also take focus when the notch is clicked; that would move typing focus out of your app on every click.
3. **The shortcut stays off by default** (recommended, as today). Turning it on in Settings is how keyboard users get this.
