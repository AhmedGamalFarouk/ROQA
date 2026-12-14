# 07. Copied text | Capture, then reuse or forget

## 1. Verdict

The audit leads with a "Pause collection" control, but the bigger risk today is silent damage: a copy longer than 400 characters is cut when it joins Copied, and clicking it later puts the cut text back on the clipboard with no warning (`src/clipboard.rs:65`, `src/host.rs:3628`). The 400 cap exists "so the store file stays small", yet Copied has not been saved to disk for some time.
Most important change: **keep each clip whole in memory up to a generous cap, and say so when a clip was cut.** Next, add a one-tap Pause beside Copied that reuses the existing setting.

## 2. Audit claims checked

This is a static read of HEAD `80bd773` plus the uncommitted edits in the shared checkout. Nothing was built and nothing ran live.

| Claim | Finding | Evidence |
|---|---|---|
| Local OCR copies recognized text | VERIFIED. Windows `OcrEngine` runs on a short worker thread and only for the user's profile languages. The result goes on the clipboard and the notch says "Copied N words." | `src/ocr.rs:188-213`, `:224-243`, `:175-185`; `src/host/screen_text.rs:84-99` |
| Copied is memory-only | VERIFIED. `Clips` does no I/O. Old `clip=` lines are purged from the store when it loads. | `src/clipboard.rs:1-2`, `src/host.rs:3587-3592`, `src/store.rs:199-202` |
| Clearing is supported | VERIFIED. There is a "Clear" capsule plus a per-clip remove cross. Clear empties ROQA's list only. The Windows clipboard and Win+V history are left as they were, and nothing on screen says so. | `src/host.rs:3606-3616`, `src/layout.rs:571` |
| Source-marked private data is skipped | VERIFIED. ROQA honours `ExcludeClipboardContentFromMonitorProcessing` and `CanIncludeInClipboardHistory=0`. It does not check the older `Clipboard Viewer Ignore` format, which some password tools set instead. | `src/clipboard_os.rs:94-117` |
| Not every sensitive string will be recognized | VERIFIED as a limit. There is no app exclusion list and no content heuristic. Anything a source does not mark gets kept. | same |
| "Verify length limits" | **Finding.** Reads stop at 2,048 UTF-16 units (`READ_UNITS`), and each entry keeps 400 chars (`MAX_CHARS`). Previews collapse whitespace onto one line. Re-copying a cut clip pastes the cut text silently. QR refuses any clip at 400 chars or more, which shows the code already knows a clip can be cut. | `src/clipboard_os.rs:23`, `src/clipboard.rs:7,65,92-94,104`, `src/host.rs:3628` |
| (Not in audit) The 400 cap's reason is stale | WRONG comment. It says the cap keeps "the store file small", but clips never reach the store. | `src/clipboard.rs:6` |
| (Not in audit) The setting doc is wrong | WRONG comment. `settings.rs` says "off removes the listener", but the listener is always on because screenshots need it. The setting only gates the read. | `src/settings.rs:74` vs `src/host.rs:1969-1970,3577` |
| (Not in audit) `encode`/`decode` live in clipboard.rs | VERIFIED. They are only used for reminder labels in the store, so they are leftovers in the wrong module. Harmless. | `src/store.rs:288,365` |
| If OCR recognises nothing, the old clipboard is preserved | VERIFIED. `Nothing`, `NoLanguage` and `Failed` never write. A cancelled picker drops the read. | `src/host/screen_text.rs:88-97` |
| After OCR show Review and Retry | ABSENT. The only result is a one-line notice. | `src/ocr.rs:175-185` |
| Hide snippets during sharing | PARTLY. A global Settings switch excludes every ROQA window from capture (`WDA_EXCLUDEFROMCAPTURE`). It is off by default, and there is no detection of sharing. | `src/native_window.rs:61-73`, `src/settings.rs:273` |
| Typing to filter | ABSENT. The notch has no keyboard focus at all (module 06 found the same), so this is a new capability. | `src/host*.rs` (no `WM_KEYDOWN` on the notch) |
| (Not in audit) Copying is on by default | VERIFIED. `clipboard: true`. The Settings row is "Keep copied text on the Shelf". | `src/settings.rs:216`, `src/settings_window/routes.rs:419` |
| (Not in audit) Clips survive a session lock | UNVERIFIED. The lock state is tracked (`native_window.rs:966-968`), but no code clears or hides clips on lock. Needs a live check. | grep, no hit for clips near lock |
| Capacity | 12 entries, shown two per row with a "More" pager. Adding an entry dedupes it and moves it to the front. | `src/clipboard.rs:5,61-74` |

Performance today fits priority 1. The listener is event driven (`AddClipboardFormatListener`). A busy clipboard is retried once with no wait. OCR runs on a worker that exits when its read is done.

## 3. Market notes

- **Raycast**: has an on/off toggle, an app exclusion list under Clipboard History > Disable Applications, and password-manager copies excluded by default. I found no documented timed pause. ([manual](https://manual.raycast.com/clipboard-history), [Windows manual](https://manual.raycast.com/windows/clipboard-history), [Teams control](https://manual.raycast.com/teams/clipboard-history-control)). Lesson: app exclusions are the expected escape hatch when sources don't mark copies.
- **Ditto / CopyQ**: offer per-app exclusion by exe name. Ditto stores history unencrypted on disk ([TweakTown](https://www.tweaktown.com/guides/11679/i-didnt-notice-windows-clipboard-history-was-dropping-my-copies-until-i-tried-this-free-app/index.html), [CopyQ security](https://copyq-de.readthedocs.io/de/stable/security.html)). Password-manager users keep asking which managers are safe ([Bitwarden forum](https://community.bitwarden.com/t/does-any-clipboard-manager-work-safely/72267)), and Bitwarden users also ask for `Clipboard Viewer Ignore` support ([thread](https://community.bitwarden.com/t/clipboard-viewer-ignore-support/19438)). Lesson: memory-only plus honouring every marker is a real selling point, so say it in the UI.
- **PowerToys Text Extractor**: drag to OCR, the result goes to the clipboard, and it needs an installed OCR language pack ([Microsoft Learn](https://learn.microsoft.com/en-us/windows/powertoys/text-extractor)). It shows no review step either. ROQA already matches it and adds a word count.
- **Windows Win+V**: a built-in history that ROQA's re-copies also feed. ROQA's list is smaller and sits closer at hand. Its difference is that it never touches disk.

Where ROQA can be different: "nothing leaves memory" as a visible promise, and a calm one-tap pause in the place you look at copies, not in a settings page.

## 4. Ranked proposals

None of these adds a thread, a timer that runs while idle, or polling.

**1. Keep clips whole and be honest when one is cut. H / S / non-UI plus one notice line / ~+300 B.**
- Raise `READ_UNITS` and `MAX_CHARS` to one cap, recommended 16,384 UTF-16 units. The worst case is 12 clips × 32 KB ≈ 400 KB, in memory only.
- A read that hits the cap marks the clip as cut. Clicking a cut clip still copies it, but adds the notice "Only the start was kept." (5 words, through the existing `show_notice`). QR then checks the cut flag instead of `>= MAX_CHARS`.
- Fix the two wrong comments (`clipboard.rs:6`, `settings.rs:74`).
- Touches: `src/clipboard.rs` (`Clips` items carry a cut flag), `src/clipboard_os.rs` (`Read::Text` reports whether the cap was hit), `src/host.rs:3581,3628`, `src/host/menus.rs:1048`.
- Perf: one bounded scan per copy on the UI thread, at most 16 K units, measured in microseconds. Risk: very large copies still stop at the cap, which is fine.

**2. Pause beside Copied. H / S / UI / ~+1 KB.**
- A quiet "Pause" capsule in the Copied header, beside Clear, flips the existing `settings.clipboard`. That is the same flag Settings uses, saved the same way, so this adds no new option.
- While paused, the empty or list state shows one line ("Paused. New copies stay out.", 5 words) and the capsule reads "Resume".
- Recommended: no timed pause. A timed resume would need a deadline and a way to show it. Add one later if people ask.
- Touches: `src/layout.rs` (header hit next to `clear_button_at`), `src/graphics/tab_art.rs` (`copied_page`, `shelf_tools`), `src/host.rs` (`click_clips`, plus a settings save through the existing bridge).
- Perf: none.

**3. Say what Clear does. M / S / UI copy / ~+100 B.**
- After Clear, show the notice "Cleared here. Windows keeps its own." (6 words).
- Optionally also empty the Windows clipboard when it holds a clip we just cleared. Recommended: don't. Touching the system clipboard surprises people.
- Touches: `src/host.rs:3606-3609`.

**4. Honour `Clipboard Viewer Ignore`. M / S / non-UI / ~+100 B.**
- One more `RegisterClipboardFormatW` check in `clipboard_os::private`. Screenshot reads get it too, through `shot_os.rs:129`.
- Market evidence shows password tools set this format.

**5. Clips on lock. M / S / non-UI.**
- Verify live whether clips stay visible on the lock screen or after unlock to another person. Recommended: keep them across lock, since the notch is hidden while locked, and only confirm it. Act only if they are visible.

**6. App exclusions. M / M / UI (Settings row and picker) / ~+3 KB.**
- Skip a copy whose clipboard owner's exe is on a list. `GetClipboardOwner` → process → exe, reusing `window_source::process_executable`, which `shot_os.rs` already uses.
- Store the exe names (settings, not contents, so the disk rule holds).
- Do this only if proposal 4 plus the existing markers still miss a manager the owner uses.

**7. OCR Review and Retry. L / M / UI.**
- A notice with "Review" opens Copied on the new clip, which is already there through the listener. "Retry" reopens the picker.
- Low value: Copied already holds the result, so Review is mostly navigation.
- Recommended later: make the existing "Copied N words." notice click through to Copied, with no new buttons.

**8. Type to filter. L / L / UI. Reopens nothing, but needs notch keyboard focus**, a new capability shared with module 06. With 12 entries, filtering earns little. Cut for now.

**Cut:** automatic hiding while sharing. Detecting a share needs polling or hooks into other apps, and that is against priority 1. The global capture switch already exists; Settings could just describe it better.

## 5. First slice

Proposal 1, plus the two comment fixes.

Done when:
- A 3,000-character copy pastes back whole from Copied.
- A copy over the cap pastes back its first 16,384 units and shows "Only the start was kept."
- QR refuses only cut clips or clips over its byte limit.
- `clipboard.rs` has a unit test covering add, cut flag and dedupe at the cap.
- No clip text is written to disk: grep the store for `clip=` and find none, and the existing purge test still passes.
- `verify.ps1` passes and the report gives the exe delta.

## 6. Design handoff

- **Pause (proposal 2)** → `cook/design/copied-pause.md`. The designer decides:
  - where the Pause/Resume capsule sits next to Clear in the header, without crowding the Files | Copied switch;
  - how the paused state reads on the empty tile and on a populated list. Use no accent, because paused is not a primary action. Use the One capsule grammar.
  - copy within the 7-word voice rules.
  - Stills: empty, populated, paused-empty, paused-populated, in Classic and Light.
- **Cut clip (proposal 1)**: no new visuals unless the designer wants a quiet "cut" mark on the capsule. If so, put it in the same spec, as a mark that is not a hairline box and not in the accent colour.
- **Clear notice (proposal 3)**: copy only. It reuses the notice row.
- Do not re-plan spacing; `cook/design/spacing-system.md` governs.

## 7. Owner decisions

1. **Keep clips whole up to about 16,000 characters, in memory only?** This raises worst-case memory to about 400 KB. Recommended: yes.
2. **Pause: just on/off, or "Pause for 1 hour"?** Recommended: on/off only.
3. **Should Clear also empty the Windows clipboard?** Recommended: no, just say that it doesn't.
4. **Do clips stay after you lock the PC?** Recommended: yes, since nothing shows while locked. A live check is pending.
5. **App exclusions list?** Recommended: not yet. First add the extra privacy marker and see whether your password manager still leaks into Copied.
6. **Should copying stay on by default for new installs?** Recommended: yes, with the Pause capsule visible right where the copies show.

## 8. Decision log (auto-decided, owner asleep)

- CEO review, mode: chose "selective expansion". The audit's pause stays, but the truncation fix goes first because it is a correctness issue.
- CEO review: cut type-to-filter and share detection (priority 1 and value). Deferred app exclusions behind the marker fix.
- Eng review: chose one shared cap for read and keep (16,384) over a separate read limit, because it is simpler and has one reason to exist.
- Eng review: chose a cut flag on each clip over refusing long copies, because refusing would leave the user wondering why a copy is missing.
- Design review: Pause uses no accent (BRAND: accent only on the one primary action). Untimed, so it needs no countdown display.
- Market: Raycast "pause" is not documented. I recorded that as unconfirmed rather than citing it.
- Skills ran as method only (`plan-ceo-review`, `plan-eng-review`, `plan-design-review` checklists applied by hand). No interactive sessions were launched, because there was no owner to answer.

## Owner answers (owner asleep, Chief auto-accepted 2026-12-14)
1 yes, 2 on/off only, 3 no (say so), 4 yes (live check pending), 5 not yet, 6 yes with Pause visible. Order: proposal 1 (whole clips, comment fixes) build; Pause capsule design cook/design/copied-pause.md then build.
