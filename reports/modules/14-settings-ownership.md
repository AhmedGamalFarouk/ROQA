# 14. Settings and ownership | Personalize, then maintain or leave

## 1. Verdict

The Settings window is in better shape than its sidebar suggests. Search is global and ranks by label. Import shows a full Now/Backup review and has a careful selective undo. Updates are signed and roll back if they fail.
The real gaps are at the edges, where you **leave** or **undo**. Leaving needs a developer script. Reset has no undo, and it wipes more than its caption says. Backups silently drop the Dock group settings.
Most important change: **an in-app "Remove ROQA" path on About.** It removes agent hooks, the startup entry and the Start shortcut, brings the taskbar back, then quits. It reuses code that already exists. Today only `scripts/uninstall.ps1` does this, and even the script leaves the shortcut behind.

## 2. Audit claims checked

Static read of HEAD `0adb757` plus the uncommitted edits in the shared checkout. Nothing was built or run.

| Claim | Finding | Evidence |
|---|---|---|
| Sidebar has twelve destinations incl. Agents and Limits | VERIFIED. General, Appearance, Dock, Notch, Timers, Water, Weather, Prayer, Limits, Agents, Hotkeys, About. | `src/settings_window/routes.rs:74-135` |
| Search is a strength | VERIFIED. Ranks exact label, then label terms, then path. Finds displays by device, agents by name, everyday words and shortcuts. Opens the page and focuses the row. | `src/settings_window/search.rs:284-411`, `:547-593`, tests `:122-184` |
| Live changes | VERIFIED. Footer reads "Changes apply as you go." | `src/settings_window.rs:188` |
| Backup review | VERIFIED. Every changed setting shows "Now / Backup". It shows pins, folders and hidden apps, "Missing here" paths, and isolated bidi text. | `src/backup.rs:511-564`, `:601-608` |
| Import undo | VERIFIED. Undo lasts until quit. It restores only settings you have not changed since, and keeps later pin groups and theme pairs. | `src/backup.rs:894-947`, tests `:1362-1439` |
| Verified updates | VERIFIED. ECDSA P-256 manifest, size and SHA-256 checks, and only two asset hosts. A failed launch restores the running exe, and cancel or quit deletes the part file. | `src/update.rs:202-242`, `:460-494`, tests `:821-1086` |
| "Stop showing this during calls" spans categories | PLAUSIBLE, UNVERIFIED by test. Search with "call" or "mic" could cover this. No user evidence either way. | `src/settings_window/search.rs:299-411` |
| Shortcut conflicts: name the failed combination | VERIFIED already: "Ctrl+Alt+3 is taken by another app." The shortcuts are fixed, so there is no rebinding. Retry works by switching the group off and on. | `src/hotkeys.rs:103-117`, `:168` |
| Explain backup omissions before export | PARTLY. Import ends with "Your display choices stay. Startup and diagnostics stay. Tool permissions stay." Export only says "Backup saved." | `src/backup.rs:557`, `src/host/preferences.rs:532-536` |
| (New) Backup covers every transferable setting | WRONG. `dockgroup`, `dockgroupopen` and `dockgroupstyle` are parsed and saved, but they are missing from the `KEYS` allowlist, so an export silently drops them. `sysbar`, `lyrics`, `updchk`, `limagy` and `limcodex` are also absent. That is likely on purpose (network or tool consent), but nothing records it. No test makes a new key pick a side. | `src/backup.rs:6-114`; `src/settings.rs` parse arms vs `KEYS` |
| Explain what disappears on update restart | WRONG (absent). It says "Update checked / Restart to finish." Timers and reminders persist in the store, but copied text, screenshots and notices are memory-only and clear. | `src/update.rs:730-779`, `src/store.rs:341-395` |
| Visible route to restore Windows and disconnect before removal | WRONG (absent in app). Only `scripts/uninstall.ps1` exists. It needs PowerShell, only *warns* about agent hooks, and leaves `ROQA.lnk`, which ROQA itself creates. | `scripts/uninstall.ps1:30-41`, `README.md:183-195`, `src/system_os.rs:42-69` |
| (New) Reset is safe ("Your pins stay.") | MISLEADING. `reset()` applies `Settings::default()`. That clears city, prayer method, display `off=` choices, hidden taskbar, diagnostics and Start with Windows. It has no undo. | `src/settings_window.rs:1720-1732`, `:1898-1902`, `src/settings.rs:34-40,195,276` |
| Contrast, text scaling, focus | PARTLY. There is a high-contrast palette, a text-contrast option and keyboard focus with reveal. Mixed Arabic/English was not checked live. | `src/settings_window.rs:331-436`, `src/settings_window/keyboard.rs:176-190` |
| "Change this" from the surface | PARTLY. Two deep links exist: city (`focus_city`) and the taskbar row (`focus_taskbar_row`). Dock and notch menus open Settings at General. | `src/host/settings_bridge.rs:98-109`, `src/settings_window/foot.rs:211-220`, `src/dock_menu.rs:124,270` |

Performance today fits priority 1. Settings is its own window on the UI thread. Backup reads and file checks run on a worker (`Facts::check`, "Worker only"). Updates run on a spawned job with one deadline.

## 3. Market notes

- **PowerToys** has Backup and restore on General. It writes one `.ptb` file to a chosen folder (OneDrive for cross-PC), restores the latest file and restarts. It does not preview and it has no undo ([Microsoft](https://learn.microsoft.com/en-us/windows/powertoys/general), [Pureinfotech](https://pureinfotech.com/backup-powertoys-settings-windows-11/)). Lesson: ROQA's review and selective undo are already ahead. Keep the single file.
- **Raycast** has "Export Settings & Data". You choose categories on import, and unchecked ones stay untouched. Its guide lists what is *not* exported, such as clipboard history ([manual](https://manual.raycast.com/import-export), [Windows](https://manual.raycast.com/windows/exporting-settings-data), [migration](https://manual.raycast.com/migration-guide)). Lesson: name the omissions in one line at export time.
- **StartAllBack** and other shell modders: guides tell users to disable the app first and then check the taskbar by hand after uninstalling. One user reports the taskbar broke until reboot ([Windows Report](https://windowsreport.com/startallback-uninstall/), [Techbloat](https://www.techbloat.com/how-to-uninstall-startallback-windows-11.html)). Lesson: a clean, in-app "leave" that hands Windows back whole is rare and worth claiming.

Where ROQA can be different: it can show the review before any import, offer undo after any reset, and leave nothing behind when you go.

## 4. Ranked proposals

**1. "Remove ROQA" on About. H / M / UI (one card) / ~+3 KB.**
- About gets one button that opens a review in the same Now/after style as import. The review lists: agent hooks it will undo (named per tool), Start with Windows off, Start shortcut removed, taskbar shown, and settings folder kept or deleted (a choice, defaulting to kept). On OK it does each step and reports any failures. Then it quits.
- Reuse what exists: `agent_hooks` undo (`strip`, own lines only), `system_os::set_autostart(false)`, the taskbar trial's restore path (module 02), and the existing quit. The one new step is deleting `ROQA.lnk` from the folder `system_os.rs:42-69` already computes. ROQA cannot delete its own running exe. Say "Delete roqa.exe yourself" as the last line rather than spawning a deleter.
- Touches: `src/settings_window/routes.rs` (About card row), `src/settings_window/sohrus.rs` (button wiring, reusing the backup review layout), `src/host/preferences.rs` (job), `src/system_os.rs` (remove shortcut), `scripts/uninstall.ps1` (also remove `ROQA.lnk`), README "Clean Removal".
- Perf: runs once on a worker for file writes. No idle cost.

**2. Every setting is in the backup or knowingly left out. H / S / non-UI / ~+200 B.**
- Add `dockgroup`, `dockgroupopen` and `dockgroupstyle` to `KEYS`. Add a `LOCAL: &[&str]` list (`off`, `diag`, `autostart`, `updchk`, `lyrics`, `sysbar`, `limagy`, `limcodex`) and a test that every key `Settings::write_lines` emits sits in exactly one list. A new key then fails `verify.ps1` until someone decides. This keeps the "explicit allowlist" intent, so nothing becomes transferable by accident, and stops the silent drop.
- Touches: `src/backup.rs` (+ round-trip test for the group keys). Perf: none.

**3. Undo reset, and an honest caption. H / S / UI (copy + one button state) / ~+600 B.**
- Before `reset()`, keep the old `Settings` for the session, the same way import keeps `Undo`. After a reset, the Reset card shows "Undo reset" until quit. Undo restores only keys that still hold the reset value, matching `Undo::restore` semantics. Here it is a whole-`Settings` compare, because reset also touches `off_monitors`, `diagnostics` and `autostart`, which `values()` does not cover.
- The caption becomes "Pins and displays stay." if reset is changed to keep `off_monitors`, `hidetaskbar` and `autostart`. **Recommended:** keep those three in reset too. A reset should not bring a dock back onto a screen the user turned off, unhide the taskbar or remove startup. Otherwise the caption must be "Clears your place and startup too."
- Touches: `src/settings_window.rs:1720-1732`, `:1898-1902`, `src/settings_window/routes.rs:946-958`. Perf: one `Settings` clone held while Settings is open.

**4. Contextual "Settings" lands on the right page. M / S / UI (menu routing, no new chrome) / ~+800 B.**
- Generalize `focus_city` into `focus_row(id)`, using the same page find, reveal and foreground-respecting focus. The dock or notch menu's "Settings" then opens on the surface's own route: a notch page opens its page's card, and a dock tile opens Dock. This is the cheap part of the audit's "Change this". **Back to the starting point is cut**: closing Settings already returns you there.
- Touches: `src/settings_window.rs:1348-1362` (rename and generalize), `src/host/settings_bridge.rs:79-109`, `src/host/menus.rs` call sites. Perf: none.

**5. Export names what stays behind. M / S / UI (copy) / ~+100 B.**
- After export: "Backup saved. Displays, startup and online choices stay here." The wording needs a designer (7-word rule). It may be two lines: "Backup saved." / "Displays and startup are not included." The list comes from proposal 2's `LOCAL`.
- Touches: `src/host/preferences.rs:532-536`.

**6. Update restart says what clears. L / S / UI (copy) / ~+60 B.**
- Ready stage: "Restart to finish.\nCopied items and shots clear." Timers and reminders persist, so only the memory-only items need naming.
- Touches: `src/update.rs:747`, `:776`.

**Cut (from the audit):**
- *Regroup the sidebar into Desktop / Attention / Daily tools / Connections / Maintenance.* There is no evidence that search plus deep links fail. A regroup reshuffles every page test (`routes.rs:1097-1127`) and every search path. Revisit only if a test of proposal 4 still shows wrong turns.
- *A session list of changed preferences with per-change restore.* Every live change already shows immediately and can be set back with the same control. Undo matters only for bulk actions (import, reset), and proposals 3 and import cover those.
- *Shortcut rebinding.* There are fixed combos with clear conflict copy. Not asked for.

## 5. First slice

Proposal 2 (backup completeness) ships alone. It is non-UI, a real silent data loss, and about 20 lines.
Done when:
- `dockgroup`, `dockgroupopen` and `dockgroupstyle` export, preview by name (with `setting_name` and `display` arms) and round-trip in a test.
- A test fails if any key from `Settings::write_lines` is in neither `KEYS` nor `LOCAL`, or in both.
- `verify.ps1` passes, and the exe byte delta is reported.
- README "Verified backups" text (if any) still matches.

Next slice: proposal 3 (undo reset). Then proposal 1 after the design spec.

## 6. Design handoff

- **remove-roqa** (`cook/design/remove-roqa.md` + stills): the About card row and button label, plus the review panel. Reuse the backup review layout: steps listed, a "keep my settings" choice, and the failure state per step. The final "delete the exe yourself" line. Calm, not alarming. No red, because Lamp stays the only accent and the primary action is the one Lamp control. Mock it in Classic and Light, at 100% and 150%.
- **reset-undo** (`cook/design/reset-undo.md`, copy plus one still): the caption text and the "Undo reset" button state in the Reset card. It reuses the existing button style.
- **export-note** and **update-restart line**: copy only. The designer confirms wording under 7 words a line. No mock needed.
- **contextual settings**: no visual change. The designer only confirms which route each menu lands on.

## 7. Owner decisions

1. **Should ROQA have a "Remove ROQA" button in About?** It undoes hooks, startup, the shortcut and the hidden taskbar, then quits. Recommend yes. Today leaving needs a PowerShell script.
2. **When you reset settings, should your display choices, the hidden taskbar and Start with Windows stay?** Recommend yes. Reset should not move the dock back onto a screen you turned off.
3. **Should System readings, lyrics and update checks stay out of backups?** Recommend yes. They are online or tool permissions, so they should be chosen on each PC.
4. **Drop the sidebar regroup the audit suggested?** Recommend yes. Test contextual links first.

## 8. Decision log (auto-decided, owner asleep)

- CEO review mode: SELECTIVE EXPANSION. Keep the audit's undo and removal points, add the backup-gap and reset findings, and cut the regroup and session change list.
- Removal deletes the settings folder? Default **kept**, with an option to delete. That is the reversible choice.
- The exe self-delete is skipped. It needs a helper process or a reboot-time delete, and spends complexity on one click.
- `sysbar`, `lyrics`, `updchk`, `limagy` and `limcodex` are classed as LOCAL rather than added to backup. Consent-like settings follow the existing "Tool permissions stay" line.
- Eng review: everything reuses existing workers, undo patterns and focus paths. There are no new threads, timers or frames. All size guesses are under 5 KB in total.
- Design review: only proposal 1 adds UI (one card and one review panel). Everything else is copy or a button state in an existing card.
- Not checked: whether a reset's `autostart=false` actually removes the Run entry through the bridge (UNVERIFIED). Mixed Arabic/English layout in Settings was not tested live.

## Owner answers (owner asleep, Chief auto-accepted 2026-12-14)
1 yes Remove ROQA button in About (designer first; keeps the settings folder by default with an option to delete; confirm step). 2 yes, reset keeps display choices, hidden taskbar and Start with Windows (caption updated). 3 yes, System readings, lyrics and update checks stay out of backups. 4 yes, drop the sidebar regroup. Build first slice now: Dock group settings in backup, a test that every setting is marked backed up or kept on this PC, reset keeps those three.
