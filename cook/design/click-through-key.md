# Click-through key

Design handoff, 2026-12-01. Authority: AGENTS.md, cook/brand/BRAND.md.

## What the user sees
Hold the chosen key (default Alt) and the dock and notch let clicks fall through to the window underneath, so a button hidden behind ROQA can be pressed. Release and they act normally again.
- While held, both fade to 55% opacity (`settle`, 260 ms) so the user can see what is behind; release fades back (`settle`). Reduced or fast motion: instant.
- Hover effects, open panels and menus drop as if the pointer left. A menu already open is not closed by the key.
- No pill, no sound, no eyes change.

## Settings row (General, under Behaviour; one new card row pair)
| row | control | copy |
|---|---|---|
| `Click through while holding a key` | switch, default on | caption: `Hold it to click what's behind ROQA.` |
| `Click-through key` | dropdown: Alt, Ctrl, Shift | caption: empty; disabled when the switch is off |

Plain Windows key names; Win is not offered (it opens Start). Search terms: click through, hold, key, alt, transparent.

## Detecting the key without a timer
Raw Input: register the host's hidden wake window for keyboard with `RIDEV_INPUTSINK` (delivers `WM_INPUT` with no focus, no hook, no polling). Read only the modifier's make and break flags (the virtual key in `RAWKEYBOARD`), and ignore all other keys at once; nothing about typing is read, kept or logged. Register only while a ROQA surface is visible, the switch is on, and no full-screen app owns the display; unregister (`RIDEV_REMOVE`) when everything hides, so hidden costs zero. A low-level hook is the fallback only if raw input proves unreliable: it runs on the host thread, so keep it as short as a flag write and a post.
- Making a window click-through: add `WS_EX_TRANSPARENT` to the existing layered windows (`NativeWindow::present` windows are layered), same trick `create_shadow` uses. Remove on release.
- Stuck key: key-up can be lost on lock screen or fast user switch. Clear the state on session lock/unlock and on topology change, and on the next raw key event of any kind.

## Build notes
- `src/native_window.rs` (style toggle, opacity via the layered blend constant), `src/host.rs` message loop for `WM_INPUT`, `src/host/interactions.rs` for pointer-leave on engage, `src/store.rs` + `src/settings.rs` + `src/settings_window/routes.rs` for the two settings, `src/hotkeys.rs` untouched (Ctrl+Alt+letter stays).
- Alt held with the Ctrl+Alt hotkeys only flickers the fade; acceptable.
- No new timer or thread. Frames only during the 260 ms fade. Anchored popups keep their owner HWND; the key must not orphan one.
- Does not affect Narrator or UIA (none exist). Test: engage, release, lock-while-held, hide while held, switch off while held, popup open while engaged.
