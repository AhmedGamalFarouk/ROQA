# 01 · First use

## 1. Verdict

Teach one useful action: park a file on the Shelf, then show how to take it out.  
First fix what counts: ROQA can mark a file as kept even when it rejected every item.  
Keep the hello optional. A skipped lesson is fine; a false confirmation is not.

## 2. Audit claims checked

Working checkout, not a live test. Paths relative to the repository root.

| Claim or premise | Finding | Evidence |
|---|---|---|
| New users get a hello. | VERIFIED for a missing store, not every unseen flag. No path or unreadable store means no automatic hello. It is marked seen at the start, not completion. | `src/store.rs:240`, `src/host.rs:1697`, `src/host.rs:1770`, `src/host.rs:4723`, `src/host/preferences.rs:175`, `src/host/preferences.rs:230` |
| It is replayable. | VERIFIED. About offers “Replay the hello”. It resets the in-memory greeting. The opening line waits for Settings to close. Full-screen activity blocks new lines. | `src/settings_window/routes.rs:891`, `src/settings_window/sohrus.rs:341`, `src/host/preferences.rs:375`, `src/host/preferences.rs:202`, `src/host/preferences.rs:211` |
| It teaches opening. | VERIFIED. Hover or click wording follows the preference. The test uses an expanded surface without notice text, not proof of understanding. | `src/host/preferences.rs:9`, `src/host/preferences.rs:194`, `src/host/preferences.rs:215` |
| It teaches tabs. | VERIFIED. A different page counts, but closing also advances. Dragging over the notch can select Shelf without a tab click. | `src/host/preferences.rs:48`, `src/host/preferences.rs:205`, `src/host.rs:3400` |
| It teaches dropping. | VERIFIED as a prompt. Skipped if Shelf is off. Opening then closing can advance it. The picker shares intake, so “kept” does not imply a drag. | `src/host/preferences.rs:49`, `src/host/preferences.rs:52`, `src/host/preferences.rs:169`, `src/host.rs:3419`, `src/host.rs:4188` |
| It teaches right-clicking. | VERIFIED as wording. It ends on issuing line four, not on opening a menu. Right-clicking the notch background leads to Settings and Quit. | `src/host/preferences.rs:13`, `src/host/preferences.rs:220`, `src/host.rs:4719`, `src/host/menus.rs:904`, `src/host/menus.rs:1171` |
| Clicking an instruction can advance it. | VERIFIED. A matching release on a settled, dismissible row calls the greeting handler without requiring the action. | `src/host/notch_clicks.rs:440`, `src/host/preferences.rs:182`, `src/host/preferences.rs:44` |
| “That measures reading, not success.” | WRONG literally. Real events and bypasses both advance it. The guide measures neither reading nor completed handoff. | `src/host/preferences.rs:24`, `src/host/preferences.rs:44`, `src/store.rs:395`, `src/host/shots.rs:175` |
| A kept signal proves an item landed. | WRONG. The flag is set **before** adding. Invalid or duplicate-only batches can add zero. A valid addition at capacity can leave the count unchanged. | `src/host/preferences.rs:149`, `src/shelf.rs:225`, `src/shelf.rs:409`, `src/shelf.rs:433`, `src/shelf.rs:437` |
| File handoff leads for newcomers; 90 seconds is achievable. | UNVERIFIED. Study hypotheses. Timer and Shelf defaults do not establish demand. The outgoing drag returns an effect, not proof of the destination's result. | `src/tabs.rs:84`, `src/shot_os.rs:366`, `src/host/shots.rs:175` |

A drop can arrive **before** the drop lesson, and each new line resets the per-line flags (`src/host/preferences.rs:221`). Issuing a notice is not the same as showing it: a busy row can queue or decline it (`src/host/notices.rs:49`, `src/power.rs:395`). Do not infer success from the line number.

## 3. Market notes

Documented interactions, not claims about first-launch screens or conversion.

- [Dropover](https://dropoverapp.com/) summons a shelf during a drag, parks items and lets people retrieve them at the destination. ROQA already has a fixed target that opens on drag. Teach that target, not a preliminary tab switch.
- [PowerToys Always On Top](https://learn.microsoft.com/en-us/windows/powertoys/always-on-top) pairs a shortcut with a visible border and uses the same shortcut to undo. ROQA can use the actual Shelf entry as feedback and show the exit route without another overlay.
- [Windows Clock](https://support.microsoft.com/en-us/windows/how-to-use-alarms-and-timers-in-the-clock-app-in-windows-10-85c050d3-792e-4802-ca6b-b4001dd0179a) lets a timer run while the app is closed. ROQA can show a running countdown without requiring a file or waiting for the alarm. Starting one must be deliberate.

## 4. Ranked proposals

Incremental release size guesses, not measurements. No new dependencies, workers, polling, idle animation, analytics or saved lesson progress.

### 1. Count accepted additions only

**Impact H · Effort S · Non-UI · `src/host/preferences.rs`**

Use `added > 0` inside `change_shelf` to record acceptance after the edit. Keep the borrowed path slice and a local boolean, then update the optional greeting after the borrow ends. Preserve earlier success on later rejection. Do not compare list lengths, rescan paths or check disk availability. This proves a new Shelf reference, not a backup or delivery.

**Cost:** constant work per batch, no extra paint or allocation. **Size:** −256 to +512 B. **Risk:** clicks and closing still bypass the lesson by design. This is a prerequisite, not the full improvement.

### 2. Replace the tab lesson with an optional handoff

**Impact H · Effort M · UI · `src/host/preferences.rs`, `src/host/notch_clicks.rs`, `src/host/notices.rs`, `src/power.rs`, `README.md`, `cook/design/first-run-greeting.md`**

Keep the opening cue. Then “Drop a file on the notch.” Only after a new entry: “Drag it from Shelf into another app.” If the person already added one during this hello, go straight to retrieval. A pre-existing entry on replay is not a new success. Give the row a visible Skip that ends this run. If Shelf is disabled, omit the task. Never enable it silently.

Prefer a small in-memory phase over more independent flags. A click or closure may dismiss help but must never trigger retrieval copy. Let picker additions count. Use the actual entry as feedback. Do not say “sent”: a nonzero shell effect cannot identify an external destination. No need to intercept outgoing drags.

**Cost:** evaluate only on existing events. Reuse the row and existing action rendering if it fits. Give queued help a distinct identity so Skip retires only its own pending cue. Never clear all plain notices or add a retry timer. **Size:** +1–4 KB. **Risk:** a prompt can become stale during a drop, replay, eviction warning or full-screen transition. Preserve the warning and suppress obsolete help. File paths can persist (`src/host.rs:1447`, `src/shelf.rs:159`); never require personal data. On a full Shelf prefer the no-file route rather than encouraging eviction.

### 3. Name the escape route

**Impact M · Effort S · UI · `src/host/preferences.rs`, `README.md`, `cook/design/first-run-greeting.md`**

Replace “Right-click for more.” with “Right-click for Settings or Quit.” Use the existing menu without opening it automatically. Skip ends immediately. The tray is a fallback (`src/tray.rs:44`, `src/tray.rs:55`).

**Cost:** static copy, same notice lifetime. **Size:** 0–512 B. **Risk:** a Shelf item can have its own menu. Test the closed notch, not the item. Ship alongside #2 if ready, independently if not.

### 4. Offer Timer without asking for setup

**Impact M · Effort M · UI · `src/host/preferences.rs`, `src/host/notch_clicks.rs`, `src/host.rs`, `src/power.rs`, `README.md`, `cook/design/first-run-greeting.md`**

Use “Try a timer” to expose the existing Timer page, not start a surprise alarm. Let the user pick a preset. Only a successful start counts (`src/host.rs:2761`, `src/host.rs:2808`); do not parse the returned message. Never pause, reset or replace a running timer. When unavailable, leave Skip and the menu route. Test a quiet hint before adding a second button.

**Cost:** reuse tab selection, timer deadlines and normal repainting. No tutorial countdown. **Size:** +0.5–3 KB. **Risk:** extra choices can delay action. Promote only if people decline file practice or arrive without a suitable file.

**Cut:** no installation survey, wizard, sample-file generator, startup switch, integration pitch or taskbar change. Ask intent in research, not in the product. Observe prayer and switching users going directly to their own task before considering separate lessons. No hard rule needs reopening.

## 5. First slice

Ship #1 alone as a correctness fix. The first visible experiment is #2 plus #3, not a claim that #1 alone improves activation.

- Exercise the production acceptance path with a duplicate-only batch and a rejected batch while waiting for a file. Neither advances an otherwise open, unclicked lesson. A mixed batch with one new path does.
- At capacity, a valid replacement counts once, the displacement warning survives, and a later duplicate cannot erase success. Picker and drop agree. No greeting means ordinary Shelf behavior.
- Retain click, close, disabled-Shelf, replay and full-screen behavior. Extend `src/host/preferences.rs:667`; test the edit-to-flag connection, not just a manually set flag. Run `scripts/verify.ps1` and compare release bytes when implementing.
- For #2 separately test early drops, stale queued cues, Skip during replay, busy notices, Settings, two displays, disabled tabs, cancelled and rejected drags. No old cue returns after Skip; no unrelated alert disappears.

**Field check:** on a private test profile and secondary display when available, ask six newcomers what they came to do before giving hints. Use a disposable file and second folder. From launch, observe whether the file really appears there within 90 seconds, then repeat without the hello. For Timer, observe a running countdown and voluntary cancellation. Record time, prompts, wrong turns and repeat success by intent, never names or contents. A skip is neither completion nor a failed transfer. Compare with the old hello on separate first exposures; treat this as qualitative.

## 6. Design handoff

Opus should read `cook/brand/BRAND.md` and the existing greeting spec first. Produce one coordinated `cook/design/first-use.md` plus mock stills under `cook/design/first-use/` before UI implementation. #1 needs no visual change.

- **#2:** show opening by hover and click, invitation with Skip, accepted entry and retrieval, duplicate/no change, early drop, disabled or full Shelf, interruption and replay. Decide how Skip differs from row dismissal and how retrieval stays legible without covering the draggable item.
- **#3:** show the final cue on the closed notch and the existing right-click menu on the originating monitor. Resolve copy fit with actual Settings and Quit labels.
- **#4:** compare a quiet hint against a secondary action, then show presets, running, busy and unavailable states. Decide whether the second action earns its space. No competing accent or automatic start.

Keep the existing capsule, Segoe UI Variable, sentence-case copy of seven words or fewer, Lamp for the primary action or eyes, and existing slide/pop with fast motion. Check Light, Classic and glass at narrow widths and mixed DPI. No progress dots, spotlight, looping gesture, global Escape grab or focus theft. Verify hit areas and clipping; do not imply untested keyboard access.

## 7. Owner decisions

- **Should everyone start with files?** Recommend an optional example, not a gate. Let people go straight to what they installed ROQA for.
- **Should Timer get a dedicated button?** Test a hint first. Add the button only if people who avoid files miss Timer.
- **Should the hello come back automatically after someone leaves?** No. Keep replay in About and store no additional progress.

**Owner answer (2026-12-13):** fix #1 now; take all three recommendations above (optional example, Timer hint first, replay-only hello).

## 8. Decision log

- **Scope:** module 01 only. Applied CEO, engineering and design review checklists non-interactively. No extra skill artifacts, external reviewers, graph generation or mockups in this one-file phase. No existing graph was available. No build or live session.
- **CEO:** hold scope. Copy alone still advances without a result. A branching wizard costs attention before value. Choose one optional action with an exit; validate repeat use before adding branches.
- **Engineering:** use the existing Shelf return value rather than a tracking system. Separate acceptance, dismissal and external delivery. Preserve store provenance, bounded notice ordering and event-driven redraws. Roll back the lesson independently of the acceptance fix.
- **Design:** plan readiness, not visual QA. Hierarchy 7/10: remove tab prerequisite. States 6/10: specify rejection and queue behavior. Journey 7/10: prove retrieval. Restraint 9/10: no extra surface. Brand 8/10: fit actual copy. Adaptation 6/10: prove mixed-DPI targets. Decisions 7/10: compare hint and button. Stills and field checks remain required.
