# 02. Desktop safety | Change desktop → recover control

## 1. Verdict

Leave the Windows taskbar alone until someone asks to hide it.
Today even a missing settings file can hide every taskbar before the welcome appears.
A countdown helps during setup. It cannot rescue a confirmed setup when its only screen disappears.

## 2. Audit claims checked

Static review of working checkout `5c6d358`, including concurrent edits. VERIFIED means a code path exists, not that Windows honored a request. No live tests.

| Claim or question | Finding | Evidence |
|---|---|---|
| Can hide the Windows taskbar | VERIFIED. One switch saves shell state, adds auto-hide if needed and requests hiding primary and secondary taskbars. No monitor filter. | `src/taskbar.rs:30`, `src/taskbar.rs:43`, `src/taskbar.rs:93`, `src/taskbar.rs:213` |
| First hide waits for a Settings click | WRONG as a premise for the trial. Default is on. Missing and unreadable stores fall back to defaults. Startup hides before posting the first guide. | `src/settings.rs:275`, `src/store.rs:187`, `src/store.rs:240`, `src/host.rs:1697`, `src/host.rs:1762`, `src/host.rs:1867` |
| Can reserve space | VERIFIED. Off by default. One setting requests a bottom strip per monitor with a dock. Putting the dock away or hiding both clears reservations on refresh. Tuck and full screen alone are not release conditions. A refusal is logged. | `src/settings.rs:199`, `src/host/dock_space.rs:46`, `src/host/dock_space.rs:104`, `src/host/dock_space.rs:141`, `src/host/dock_space.rs:170` |
| Can auto-hide | VERIFIED. Dock and notch have separate policies and track overlap per monitor. Edge reveal is distinct from explicitly hiding both. | `src/host/interactions.rs:253`, `src/host/interactions.rs:276`, `src/host/interactions.rs:305`, `src/host/menus.rs:63` |
| Can change full-screen behavior | VERIFIED. Global policy, tracked by display. Normal visibility logic hides the dock and can leave a slim notch strip on the affected screen. | `src/host.rs:4038`, `src/host.rs:4049`, `src/host.rs:4076`, `src/host.rs:4092` |
| Can appear on selected monitors | VERIFIED. Both start enabled everywhere. One off-list excludes both kinds together; dock and notch switches are global. A clean presentation screen is possible already, not independent placement. | `src/settings.rs:190`, `src/settings.rs:434`, `src/settings.rs:878`, `src/host.rs:1915`, `src/settings_window/displays.rs:96` |
| Exit restores Windows | VERIFIED as an attempt. Turning hiding off drops the guard, as does normal exit. Sign-out explicitly restores. This reapplies saved shell state and requests showing all bars, not an exact snapshot of each window. | `src/host/settings_bridge.rs:281`, `src/taskbar.rs:110`, `src/taskbar.rs:228`, `src/native_window.rs:944` |
| Must know how to quit to recover | WRONG literally. Settings can undo hiding. Tray and surface menus offer Settings and Quit; commands can show Settings, reveal surfaces or quit. Plain second launch is rejected, not routed to Settings. | `src/settings_window/routes.rs:273`, `src/host/menus.rs:902`, `src/host/menus.rs:1171`, `src/tray.rs:44`, `src/ipc.rs:50`, `src/host.rs:3657`, `src/main.rs:111`, `src/host.rs:4414`, `src/ipc.rs:154` |
| People can find those exits without a tray or shortcut | UNVERIFIED. The caption mentions closing ROQA, not how. Settings has keyboard focus and Escape handling; reaching it from a hidden desktop is a different question. | `src/settings_window/routes.rs:276`, `src/settings_window/keyboard.rs:17`, `src/settings_window/keyboard.rs:98`, `src/host/menus.rs:63` |
| Unplug always leaves a control | WRONG. Startup and Settings keep one monitor enabled. A valid hot-unplug refresh can remove the last enabled surface without that check. Error retries do not cover a successful read. | `src/settings.rs:377`, `src/host.rs:1700`, `src/host/settings_bridge.rs:262`, `src/host/dock_space.rs:203`, `src/host/dock_space.rs:235`, `src/host.rs:4526` |
| Lock, Explorer restart and app restart undo hiding | WRONG. Lock records state; unlock wakes. Shell recreation clears stale reservations and the host requests hiding again. A new run reads the saved switch again. | `src/native_window.rs:160`, `src/native_window.rs:965`, `src/host/dock_space.rs:128`, `src/host.rs:3711`, `src/settings.rs:491`, `src/settings.rs:687`, `src/host.rs:1762` |
| Crash recovery is guaranteed | UNVERIFIED in practice, not guaranteed by code. A watcher waits for process exit, not a hung UI. Hiding proceeds even if it could not start. | `src/taskbar.rs:215`, `src/taskbar.rs:238`, `src/taskbar.rs:254`, `README.md:18` |

**Counterexample to test first:** A is excluded, B enabled, taskbar hidden, Settings closed. Unplug B. A alone is valid (`src/topology.rs:37`). If unchanged, A is not placed again (`src/topology.rs:49`); if changed, placement skips it (`src/host.rs:1915`). B's surfaces disappear. The loop checks requested kinds, not actual windows. Even a show command still calls filtered placement (`src/host.rs:1901`). This is a reachable code path, not a reproduced incident. Separately, tray “Hide dock and notch” does not drop the taskbar guard.

## 3. Market notes

- [Windows taskbar](https://support.microsoft.com/en-us/windows/customize-the-taskbar-in-windows-0657a50f-0cc7-dbfd-ae6b-05020b195b07) keeps an edge reveal and separates showing the taskbar on all displays from auto-hide. ROQA suppresses the bar itself. Say which screens change before the click and preserve Windows' own auto-hide choice on return.
- [GNOME Displays](https://help.gnome.org/gnome-help/look-resolution.html) tests a change for 20 seconds, reverting without confirmation. Borrow the safe outcome, not the duration as evidence. ROQA must also recover after confirmation when the display arrangement changes.
- [PowerToys FancyZones](https://learn.microsoft.com/en-us/windows/powertoys/fancyzones) lets people select monitors for layouts and offers a separate response to resolution changes. ROQA can show dock coverage in the map without adding a layout editor.

## 4. Ranked proposals

Impact is harm avoided, not measured frequency. Effort is relative. Size ranges are release-exe guesses. No new dependencies, permanent threads, idle polls or animation clocks.

**1. Start alongside Windows. H / S / non-UI / about −100 to +100 B.** Change the default, not the welcome flow. Preserve explicit saved values, including `1` written by an old default: there is no reliable consent history in that bit. Missing values, reset-to-default and unreadable stores should not request hiding. Touch `src/settings.rs`, `src/store.rs` tests and `README.md`. No additional steady-state work; avoids starting the watcher on default runs. Check bottom-edge overlap with native auto-hide.

**2. Restore Windows when the last route disappears. H / M / non-UI / +1–4 KiB.** On a settled topology with no eligible display, relinquish the taskbar guard without turning ROQA on for an excluded projector. Also release it on explicit Hide both. Do not infer loss from momentary visibility, tuck, full screen, animation or an invalid monitor read. Keep bounded error retries. Never silently re-hide on reconnect; reconcile the switch, store and open Settings. Turn the switch off rather than invent a paused mode. If saving fails, still restore now.

- Touch `src/host/dock_space.rs`, `src/host/menus.rs`, `src/host/settings_bridge.rs`, `src/host.rs`, `src/settings.rs`, `src/topology.rs` tests. Reuse guard drop and reservation cleanup. Compare borrowed device names only on change. Do not run the keep-one clamp on an excluded-only snapshot just to save the switch. Check that a later unrelated save does not enable the projector.
- Test unchanged and resized survivors, invalid snapshots, rapid redock, Hide both, full-screen exit, previous Windows auto-hide and Explorer recreation. Assert restoration once, no stale reservation, no overwritten monitor choice. If the last surface disappears, verify delivery of reconnect events before promising automatic return.

**3. Refuse unprotected replacement. H / M / UI / +1–5 KiB.** Make guard acquisition fallible before changing the shell. If watcher creation fails, leave Windows alone, keep ROQA running and show a Settings failure. This is not protection against hangs or proof the child stayed alive. Use the same path at startup, live apply and backup restore (`src/host/preferences.rs:596`). Check success before publishing the switch; preserve unrelated edits. Correct the README's unconditional crash claim.

- Touch `src/taskbar.rs`, `src/host.rs`, `src/host/settings_bridge.rs`, `src/host/preferences.rs`, `src/settings_window.rs`, `README.md`. Reuse the helper, `Result` and owned handle. No UI-thread waits. Test launch failure, ordinary quit, forced parent exit and repeated enable/disable.

**4. Make replacement a reversible trial. H / M / UI / +4–12 KiB.** Keep the audit's idea, but only for a new off→on request, including import, not every restart. Show a nonmodal confirmation in Settings on the initiating display, independent of dock and tray. Require a visible host before hiding. Keep the pending guard out of saved settings. Keep transfers it to the desktop; Restore, Escape, close, timeout, lock, loss of the initiating display or failed presentation drop it. Cancel on conflicting edits; never replace a pending request. Confirmed setups still need #2.

- Touch `src/host.rs`, `src/host/settings_bridge.rs`, `src/host/preferences.rs`, `src/host/dock_space.rs`, `src/native_window.rs`, `src/settings_window.rs`, `src/settings_window/keyboard.rs`, `src/taskbar.rs`. One optional deadline in the existing wait set (`src/host.rs:4480`), next whole-second text update only while visible. Check expiry before accepting Keep. Lock must notify the host promptly, not merely set a flag. A blocked host cannot guarantee a 15-second rollback; test tray menu tracking, sleep and resume. No hard time guarantee without independent enforcement.
- Test save during trial, import/undo, timeout vs late Keep, Settings destroyed, origin lost with another enabled screen, lock, crash and restart. Never persist a pending hide. Test closing Settings separately from quitting ROQA.

**5. Make reopening ROQA a way back. M / M / UI / +1–4 KiB.** Route an intentional second launch to existing `ShowSettings` and expose “Restore Windows taskbar” when hiding is active. Bring an off-screen window into a connected work area. Do not steal focus on duplicate startup/update launches or treat access denial as proof of a reachable resident. If intent cannot be distinguished, defer automatic raising.

- Touch `src/main.rs`, `src/ipc.rs`, `src/host/settings_bridge.rs:77`, `src/settings_window.rs`, `src/settings_window/routes.rs`. Event only. Test already open, hidden both, disconnected origin, keyboard-only and unreachable resident. This does not replace automatic recovery.

**6. Explain what each display switch changes. M / S / UI / +1–4 KiB.** Add top/bottom silhouettes to the existing display map and “Hides the taskbar on all displays” by the switch. Distinguish requested reservation from actual placement, or omit reservation status. Draw only on existing layout/paint invalidations. Touch `src/settings_window/displays.rs`, `src/settings_window/routes.rs`, `src/settings_window.rs`. Test stacked, negative-offset, mixed-DPI and tiny displays. Do not imply a clickable edge or per-screen Windows setting.

**Cut for now:** independent per-edge assignment, a second onboarding flow, a permanent rescue overlay, another hotkey and a cross-product motion rewrite. The off-list already handles a clean presenter display. Prototype independent placement only if people need a notch without a dock on one screen and the reverse on another. Keyboard recovery in Settings belongs in #3–5; it does not establish dock/notch accessibility.

## 5. First slice

Ship #1 independently. One default, its tests and accurate documentation. No new switch, migration, trial or welcome changes. Do not describe this as fixing unplug for existing users.

- Replace the coupled assertion at `src/settings.rs:1277`. Caps Lock stays on. Taskbar hiding and reserved space start off. Dock and notch still start on.
- Test missing, unreadable, corrupt, v1 and later stores lacking the key. Assert no hide request; unreadable stores keep their no-write behavior (`src/store.rs:245`, `src/store.rs:334`). Round-trip explicit `0` and `1` unchanged. Verify a default backup does not silently opt in.
- Run `scripts/verify.ps1` after implementation and record byte delta. On an isolated Windows test desktop with the test monitor, check clean launch, maximized window, bottom edge, explicit hide, quit and relaunch with native auto-hide both on and off. Taskbar changes are global: a private ROQA store alone does not isolate the owner's shell.
- **Replacement rollout gate:** after #2–4, ask a newcomer to hide, then unplug during trial and again after Keep with the survivor excluded. No hint, tray, command or memorized shortcut. Require usable Windows controls, no unwanted ROQA on the excluded screen and no stranded user. Also test lock/unlock, Explorer restart and forced termination. Record time and wrong turns only. No live evidence yet.

## 6. Design handoff

Opus designer first, before UI implementation. Each path is a future spec plus adjacent mock stills. Baseline: `cook/brand/BRAND.md` §§2–4, 7–10 and existing Settings keyboard cues.

- **#3–4:** `cook/design/desktop-trial.md` plus `cook/design/desktop-trial/*.png`. Show preflight, watcher failure, 15 seconds, final second, kept, restored and interrupted states. Decide where confirmation stays visible as the work area changes. Lead with “Keep this desktop?” and “Windows returns in 15 seconds.” Restore has initial focus; Keep requires deliberate action. Show focus order, Escape, close, focus return and no accidental confirmation from the initiating key. No animated ring or alarming red countdown.
- **#5:** `cook/design/desktop-recovery.md` plus `cook/design/desktop-recovery/*.png`. Show Settings reopened from both-hidden, already-open off-screen and restored states. Decide how the action stays above the fold without competing with another primary action. Include save failure. Do not promise success merely because a request was sent.
- **#6:** `cook/design/display-scope.md` plus `cook/design/display-scope/*.png`. Show one screen, projector excluded, vertically stacked mixed scales and cramped fallback. Decide minimum legible map size and text fallback. Use shape plus words, not color alone. Show why an excluded screen can still lose its Windows bar.
- Across all: calm capsule controls, one Lamp primary, neutral ink focus, Segoe UI Variable, tabular seconds, brief sentence case. Include Classic, Light, narrow width, large text, keyboard and fast-motion states. Prefer still recovery controls. Test whether someone can explain scope before acting and find Restore without coaching.

## 7. Owner decisions

- Should new installs keep Windows visible? **Yes.** Preserve saved choices. Do not guess who consciously picked the old default.
- If the last enabled screen disconnects or both surfaces are deliberately hidden, should Windows stay back after reconnect? **Yes.** Require a new opt-in rather than surprise re-hiding. Never move ROQA onto an excluded screen to solve this.
- Should a missing crash helper prevent hiding? **Yes.** Keep the rest of ROQA usable.
- Should the trial last 15 seconds? **Start there and test.** An expired trial is safe and repeatable. Do not auto-confirm.
- **Reopens: no Narrator or UI Automation support on dock/notch** if pursuing the audit's full screen-reader proposal. **Recommendation: separate owner decision, not a dependency.** First test keyboard and spoken access to independent Settings recovery. Keep Windows Animation effects policy unchanged.

## 8. Decision log

- CEO review: selective expansion. Retain reversibility as the goal, move prevention and post-confirmation loss ahead of countdown polish. Reject “can quit” as the success metric. Success is regaining usable controls without instruction.
- Engineering review: named module, not the shared diff. Reuse `Taskbar` ownership, settled monitor reads, existing IPC and host deadlines. Prefer borrowed slices, fallible acquisition and deterministic transition tests (Rust best practices chapters 1, 3–5). No new framework or service. Size guesses require release measurement.
- Design review: scope before action, explicit failure and expiry, calm recovery, no decorative dashboard, brand controls, keyboard and mixed-scale coverage. Leave confirmation placement and narrow-map fallback to Opus. Do not bundle a global accessibility policy reversal.
- Method limits: applied planning checklists non-interactively. The one-report restriction excludes gstack state/log writes, generated graphs, extra reviewers and mockup files. Used cards and source spans directly, plus public product documentation. No builds, captures, launches or commits. Exe delta from this report: 0 B, no binary built.

## Owner answers (2026-12-13)

- #1 dropped. Keep the Windows taskbar hidden by default: ROQA's dock and the Windows taskbar both at the bottom compete for the same edge.
- #2 changed: when ROQA loses its last enabled display (or both surfaces are hidden), restore the Windows taskbar only **until ROQA is back on**; when an enabled display returns or ROQA shows again, hide it again automatically. The switch stays on; the pause lives in memory only, never in the store.
- #3 yes. #4 yes, start at 15 seconds. #5 yes. #6 yes.
- No Narrator or screen-reader support (hard rule stands).
