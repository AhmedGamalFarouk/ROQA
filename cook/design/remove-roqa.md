# Remove ROQA

Status: spec for the implement worker. Designer: Opus 5.5 worker, 2026-12-14.
Covers module 14 proposal #1 (`reports/modules/14-settings-ownership.md` §4, §6), owner answer 1 of 2026-12-14: a "Remove ROQA" button in About, confirm step, settings folder kept by default with an option to delete.
Base: `cook/brand/BRAND.md`, `cook/design/spacing-system.md` (rows 44/56, margin 24, text edge 16, card label 20 + 8, card radius 12, footer 56, controls 32), `cook/design/desktop-safety.md` (footer slot, warning glyph, fresh-press rule, Restore path).
Stills: `cook/design/remove-roqa/*.png`, drawn by `remove-roqa/render.py` on the desktop-safety mock window (drawn, not captured).

## The one idea

Removal is the **Reset card's pattern, one card lower**. A last card on About, "Remove ROQA", holds one neutral button. Pressing it opens the review in place, inside the same card: what ROQA will do (in the order it does it), one switch for deleting settings, and the Reset-style question row with Keep and Remove. No new control type, no new window, no dialog. Nothing in this flow uses Lamp: removal is not the primary action, and Keep (the safe answer) has focus.

## Copy (every line 7 words or fewer, no em dashes, no exclamation marks)

| Where | Text | Words |
|---|---|---|
| Card label | Remove ROQA | 2 |
| Idle row, left | Puts Windows back as it was. | 6 |
| Idle row, button | Remove ROQA | 2 |
| Review, per agent with hooks added | Undo {agent} hooks. ({agent} = `Spec::label`, e.g. "Undo Claude Code hooks.", "Undo Claude Code questions hooks.") | 3 + name |
| Review, startup | Stop starting with Windows. | 4 |
| Review, shortcut | Remove the Start menu shortcut. | 5 |
| Review, taskbar | Show the Windows taskbar. | 4 |
| Review, settings (switch off / on) | Keep your settings and pins. / Delete your settings and pins. | 5 / 5 |
| Review, always | Quit ROQA. | 2 |
| Review, last line (secondary ink) | Then delete roqa.exe yourself. | 4 |
| Switch | Also delete my settings and pins / Off keeps them for next time. | 6 / 6 |
| Question row | Remove ROQA from this PC? | 5 |
| Question buttons | Keep, Remove | 1 each |
| Footer while working | Removing ROQA. | 2 |
| Result, done lines | Claude Code hooks undone. / Startup off. / Start menu shortcut removed. / Taskbar is back. / Settings and pins kept. / Settings and pins deleted. | 2–4 |
| Result, failed lines (warning glyph + ink) | Couldn't undo {agent} hooks. / Couldn't turn startup off. / Couldn't remove the shortcut. / Taskbar still hidden. / Couldn't delete your settings. | 3–4 |
| Result, last line (secondary) | ROQA is still running. | 4 |
| Result question row | Some steps didn't finish. | 4 |
| Result buttons | Try again, Quit anyway | 2 / 2 |

Agent names are data, not copy: "Undo Claude Code questions hooks." is 5 words with the name; no line goes over 7 with the current eight labels.

## States

| State | Still (Classic / Light) | What shows |
|---|---|---|
| Idle | `01-idle-classic.png` / `01-idle-light.png` | Last card on About, under Reset. One `Kind::Btn` row: "Puts Windows back as it was." left, "Remove ROQA" neutral button right. |
| Review | `02-review-classic.png` / `02-review-light.png` | The idle row is replaced (like `RESET` → `RESET_KEEP`/`RESET_YES`). Top: a `Kind::Note` with one line per step, 20 DIP a line, 8 above and below. Then the switch row. Then the question row: question in 13/600 left, Keep (focused) and Remove right, both neutral. The page reveals the card top the way Import's preview does (`reveal_extra_top`). |
| Review, delete on | `03-review-delete-classic.png` / `-light` | The switch is on; the settings line reads "Delete your settings and pins." The list changes in place, nothing else moves. |
| Working | `04-working-classic.png` / `-light` | Keep and Remove hide; the footer status says "Removing ROQA." (13/600). The review lines stay so the person sees what is happening. Short: file and registry writes on a worker. |
| Done (all steps succeeded) | no still (nothing to show: ROQA has quit) | ROQA opens File Explorer at roqa.exe's folder with roqa.exe selected, then quits through the normal quit path. What the person sees: dock and notch gone, taskbar back, the file they were told to delete highlighted. That is the finished read; the review already said "Then delete roqa.exe yourself." |
| Some steps failed | `05-failed-classic.png` / `05-failed-light.png` | ROQA does not quit. The list turns into results, one line per step in the same order: done lines in plain ink, failed lines with the desktop-safety warning glyph and ink (never red, never Lamp). Last line "ROQA is still running." in secondary ink. Question row: "Some steps didn't finish." with Try again (focused, reruns only the failed steps) and Quit anyway. The settings line reflects what happened. |
| Large text 150% | `06-review-150.png`, `07-review-150-light.png` | Rows grow with text (56 → 84, lines 20 → 30). Keep and Remove grow to their text plus 32 (never under 84) instead of the fixed 176 share Reset uses. When text plus both buttons do not fit, the Btn row stacks as today (`place.rs` `stacked`). |
| Keyboard | `08-keyboard.png` | 1 initial focus Keep, 2 Tab to Remove, 3 Shift+Tab from Keep to the switch. |

## What it lists, and in what order

The review shows only what applies on this PC, in the order ROQA does it. Outside ROQA first, ROQA's own folder last, quit at the end:

1. **Agent hooks**, one line per agent whose status is `Status::Added` (`agent_hooks::status`), in `AGENTS` order. Hooks come first because a hook left behind makes every agent session show errors once roqa.exe is gone, and undoing them needs ROQA's own exe path while it still runs.
2. **Startup**: only when the Run value `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\ROQA` exists (or `autostart=1`).
3. **Start menu shortcut**: only when `%APPDATA%\Microsoft\Windows\Start Menu\Programs\ROQA.lnk` exists and points at this exe. A link to another exe is someone else's and stays.
4. **Taskbar**: only when hiding is on (`hide_taskbar`). Shown last before quit so the desktop is whole when ROQA leaves.
5. **Settings**: always shown, keep or delete per the switch.
6. **Quit ROQA**, then the exe line.

If a step does not apply it is not listed and not counted; nothing reads "already done". A PC where ROQA never added anything shows only steps 5 and 6.

## Confirm rules (reused, nothing new)

- Pattern: the Reset row (`confirm_reset`): the trigger button hides, Keep + Remove show in its place, Keep takes focus. Either Keep or Escape puts the idle row back and focuses its button.
- Remove needs a fresh press, the desktop-safety rule: the key that opened the review does nothing on Remove until released; held repeats are ignored.
- The switch starts off every time the review opens. It is not saved: it is part of this one question.
- Leaving About, closing Settings, or a backup import while the review is open cancels it (like Reset).
- After a failure, Try again reruns only the failed steps; Quit anyway quits through the normal path (the taskbar guard still restores the taskbar on drop).

## Where the shortcut and startup entries live (for the builder)

| Entry | Written by | Path / key | Undo |
|---|---|---|---|
| Start menu shortcut | `system_os::ensure_start_shortcut` → `write_start_shortcut` (worker "roqa-shortcut", release builds only, skipped for a test profile via `redirected`) | `known_folder(&FOLDERID_Programs).join("ROQA.lnk")`, i.e. `%APPDATA%\Microsoft\Windows\Start Menu\Programs\ROQA.lnk` | New: delete it only if `IShellLinkW::GetPath` (same read `write_start_shortcut` does, `needs_write`) points at `current_exe()`. Same test-profile and debug guards. Also add it to `scripts/uninstall.ps1` and the README "Clean Removal" line in the same commit. |
| Start with Windows | `system_os::set_autostart(true)`; re-written at start-up by `repair_autostart` | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, value `ROQA` = `"<exe>" --autostart` | `set_autostart(false)` (already treats a missing value as removed), plus save `autostart=0`, or `repair_autostart` puts it back next start if settings are kept. |
| Agent hooks | `agent_hooks::plan(spec, home, exe, true)` + `apply` | per `AGENTS`: `.claude/settings.json` (Claude Code, Claude Code questions), `.codex/hooks.json`, `.gemini/settings.json`, `.gemini/config/hooks.json`, `.cursor/hooks.json`, `.copilot/hooks/roqa-agent-status.json`, `.config/opencode/plugins/roqa-agent-status.js` under `%USERPROFILE%` | `plan(spec, home, exe, false)` + `apply`, own lines only, the same path the Agents page Undo button takes. |
| Hidden taskbar | `hide_taskbar` (store key `hidetaskbar`), applied by the taskbar guard | Explorer state, not a file | The desktop-safety Restore path, and save `hidetaskbar=0` when settings are kept. Report "Taskbar is back." only once ROQA sees the taskbar visible (desktop-safety #5 rule). |
| Settings and pins | `store.rs` | `%LOCALAPPDATA%\ROQA\` (`store.roqa` and the rest of that folder) | Kept by default. Delete the folder only when the switch is on, and then skip the quit-time save so quitting does not write it back. The Diagnostics report file is wherever the person chose; it is not in that folder and is not touched. |
| roqa.exe | the person | wherever they put it | Not deleted (a running exe cannot delete itself; no helper process). Explorer opens with it selected. |

When settings are kept, the kept store must not undo the removal on a later start: save `autostart=0` and `hidetaskbar=0` before quitting. Agent hooks are not in the store, so nothing re-adds them.

## Layout

- Card order on About: ROQA, Online, Settings and pins, Diagnostics, Reset, **Remove ROQA** (last: the rarest, most final action sits at the end of the page).
- Card label 15/600 at 20 + 8, panel radius 12, rows inset 16, as every card.
- Review lines 13 ink, 20 DIP each; the exe line 12 secondary ink. No bullets, no glyphs in the review (glyphs appear only on failed result lines).
- Question row 56 high, question 13/600; buttons 32 high, capsule, 8 apart; Keep left of Remove, focus on Keep, both neutral fill (`draw_push` default, not in the `primary` list).
- Search: "remove", "uninstall", "delete" find the card (`search.rs` labels), and open the idle row, never the review.

## Motion

None new. Rows swap the way Reset's do (layout, no tween). Footer status uses the existing swap.

## Code map (for the implement worker; match on symbols)

| Surface | Where | Change |
|---|---|---|
| Card and rows | `src/settings_window/routes.rs` About page (`route: 11`), after the Reset card | New card: `REMOVE` (Btn), `REMOVE_TEXT` (Note), `REMOVE_DATA` (Check), `REMOVE_KEEP` + `REMOVE_YES` (Btn pair, like `RESET_KEEP`/`RESET_YES`). Add to page tests and search ids. |
| Visibility, focus | `src/settings_window/sohrus.rs` `visible`, `confirm_reset` | Same shape as reset: one `remove` flag plus a `remove_result` state. |
| Placement | `src/settings_window/place.rs` `RESET_KEEP` cases | Pair placement shared with Reset; widths grow with text at large sizes. |
| Job | `src/host/preferences.rs` (or the settings bridge) | One worker runs the steps in the listed order and returns per-step results; the UI thread applies the taskbar restore and quit. |
| Shortcut removal | `src/system_os.rs` beside `write_start_shortcut` | New `remove_start_shortcut()`, same guards. |
| Script, README | `scripts/uninstall.ps1`, `README.md` "Clean Removal" | Script also removes `ROQA.lnk` (when it targets roqa.exe); README names the in-app path first. |

No new window, timer, thread type, font, glyph or colour. One `explorer.exe /select,` launch at the very end.

## Open questions (recommendation first)

1. **Finish on success.** Recommended: quit and open Explorer at roqa.exe, no message (the result is visible). Alternative: keep Settings open on a "ROQA is removed." result with a Quit button; costs locking the rest of Settings so nothing re-adds startup or hooks before quit.
2. **Remove neutral, Keep focused.** Recommended, per the brief (removal is not primary). Alternative: none; Lamp here would nudge people to leave.
3. **Show steps that do not apply.** Recommended: hide them (shorter, honest). Alternative: list all with "already done", which reads like a checklist the person must verify.

## Mock limits

Drawn, not captured. The About page is shown scrolled to Reset; the shared mock header does not grow with large text, so the 150% stills overlap the page title (not product). Rail icons are the shared mock's approximations. Agent list shows two agents as an example.

## GSTACK REVIEW REPORT

| Runs | Status | Findings |
|---|---|---|
| plan-design-review / design-review (worker, spec mode, no live app) | DONE_WITH_CONCERNS | 3 owner questions above; no live check of Explorer launch, focus or large text; outside voices not run (worker brief: no sub-agents) |
