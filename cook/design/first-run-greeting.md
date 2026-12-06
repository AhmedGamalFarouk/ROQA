# First-run greeting

Design handoff, 2026-12-01. Authority: AGENTS.md, cook/brand/BRAND.md. Text mock only.

## What the user sees
On a brand-new install Settings stays closed (changed 2026-12-06, `settings-split.md`): the notch pill shows the eyes playing `HELLO` (squash in, settle, fade out) and a four-line hello on the existing notice row. It carries the old Settings guide's notch and Shelf steps. Each line waits for the user to do the thing, never a timer chain. A click on a line moves on.

| step | pill line | moves on when |
|---|---|---|
| 1 | `Hover to open me.` (open-by-click users: `Click me to open.`) | the notch opens (hover or click) |
| 2 | `Pick a tab to switch.` | a tab is chosen, or the notch closes |
| 3 | `Drop a file to keep it.` | a file lands on the Shelf, or the user opens and closes the notch; skipped when the Shelf tab is off |
| 4 | `Right-click for more.` | it has shown once (hold, or any click) |

- Lines are 4 words, sentence case, period, no emoji. The eyes stay at rest; no dots, no "1 of 3", no arrows, no accent bar. Notice style is the existing plain notice (capsule, ink on body).
- Motion: notice in and out use `slide`; eyes use the existing `HELLO` and `pop`. Nothing loops.
- Never over a full-screen app (same rule as other peeks). A held prayer, timer or device notice goes first; the greeting queues behind it (`power::announce`, merge, never replace).
- Skip: Quit ends it. Esc is not wired (the notch never takes keyboard focus; a global Esc grab would steal Esc from every app). No "Got it".
- Replay: About › ROQA › **Replay the hello** queues it; it plays once Settings closes and does not change `guide_seen`.

## Rules
- No new flag: a first run writes `guide_seen` at once and starts the hello; it is held in memory only. Not reset by Reset to defaults or by import.
- Only a genuinely missing store (`first_run`). Corrupt or unreadable stores never greet.
- The Settings guide is gone; the Displays step was dropped (every monitor shows ROQA by default, and line 4 leads to the menu that holds Settings). The hello waits while Settings is open.

## Build notes
- State: `src/host/preferences.rs` (`Greeting`, `greeting_line`, `refresh_greeting`); `start_first_guide` marks `guide_seen` and starts it.
- Lines: `src/host/notices.rs` (`power.announce`, `show_progress` is the model); queue behind existing notices, never replace.
- Eyes: `src/eyes.rs` `poke` already plays `HELLO`; call it once, no new steps.
- Step advance: react to the existing notch open, tab-change and close events in `src/host/notch_clicks.rs` / `interactions.rs`. No timer except the notice's own hold deadline. No threads.
- Test: step order, flag set once, skipped when store existed, not shown over full-screen, queues behind a timer notice.
