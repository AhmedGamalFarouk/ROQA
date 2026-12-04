# First-run greeting

Design handoff, 2026-12-01. Authority: AGENTS.md, cook/brand/BRAND.md. Text mock only.

## What the user sees
On a brand-new install, after the Settings first guide is skipped, finished or closed, the notch pill shows the eyes playing `HELLO` (squash in, settle, fade out) and a three-line hello on the existing notice row. Each line waits for the user to do the thing, never a timer chain.

| step | pill line | moves on when |
|---|---|---|
| 1 | `Hover to open me.` | the notch opens (hover or click) |
| 2 | `Pick a tab to switch.` | a tab is chosen, or the notch closes |
| 3 | `Right-click for more.` | it has shown once (hold 5 s, or any click) |

- Lines are 4 words, sentence case, period, no emoji. The eyes stay at rest; no dots, no "1 of 3", no arrows, no accent bar. Notice style is the existing plain notice (capsule, ink on body).
- Motion: notice in and out use `slide`; eyes use the existing `HELLO` and `pop`. Nothing loops.
- Never over a full-screen app (same rule as other peeks). A held prayer, timer or device notice goes first; the greeting queues behind it (`power::announce`, merge, never replace).
- Skip: any Esc, or Quit, ends it. Nothing to click, no "Got it".

## Rules
- One saved flag in the store, `greeted`. Written when step 3 shows, or when a step is dismissed. Never shown again. Not reset by Reset to defaults or by import (stays local, like the guide marker).
- Only a genuinely missing store (the same `first_run` check the Settings guide uses). Upgrade users with an existing store start with `greeted` true. Corrupt or unreadable stores never greet.
- The Settings guide keeps its job (displays, notch, Shelf). This greeting only teaches the notch itself, so it waits until Settings closes to avoid two tours at once.

## Build notes
- Flag: `src/store.rs` (`guide_seen` sits beside it), read in `src/host.rs` start-up where `first_run` is known; set through `src/host/preferences.rs` (`mark_guide_seen` is the pattern).
- Lines: `src/host/notices.rs` (`power.announce`, `show_progress` is the model); queue behind existing notices, never replace.
- Eyes: `src/eyes.rs` `poke` already plays `HELLO`; call it once, no new steps.
- Step advance: react to the existing notch open, tab-change and close events in `src/host/notch_clicks.rs` / `interactions.rs`. No timer except the notice's own hold deadline. No threads.
- Test: step order, flag set once, skipped when store existed, not shown over full-screen, queues behind a timer notice.
