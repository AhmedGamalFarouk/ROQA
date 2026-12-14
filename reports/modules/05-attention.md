# 05. Attention | An event arrives: act or defer

## 1. Verdict

First fix a shared-slot bug. A download notice that has to wait its turn can lose its click target: the next download overwrites the one stored path, so the first notice opens nothing when clicked. AGENTS.md lists this pattern ("a later writer never silently replaces an earlier one").
Second, a timer that ends during a full-screen app only chimes. Nothing visible is left for afterwards. Hold one "Timer done" line until full screen ends, the same way the morning and evening adhkar are held.
The audit's main ask, "define three outcomes", mostly exists already in `power.rs`. Write the existing rules down as one collision test. Do not redesign them.

## 2. Audit claims checked

Static review of `c5aa56f` plus uncommitted edits in the shared checkout. No build, no live test. VERIFIED means the code path exists, not that a person saw it.

| Claim | Finding | Evidence |
|---|---|---|
| One compact row carries media, device changes, downloads, reminders, agent prompts and personal notices | PARTLY. The row (`Power`, one `Extra` per notice) carries devices, drives, downloads, Windows notifications, reminders, water, agent questions, progress and status, keys, rain, prayer, updates and the hello. **Media is not on the row.** A new song uses the tucked-notch peek, outside the queue. | `src/power.rs:151-180`, `src/host.rs:2448` |
| Dismissal protections and suppression rules exist | VERIFIED. Rows with buttons (Ask, Eject, Snooze, Water, update steps) are `guarded`: nothing takes their row. A plain notice of 3 s or more keeps the row until it ends. For its first 2 s (`FIRM`), a notice is not cut by a shorter one. A hovered notice is held, then ends 2 s after the pointer leaves. A click counts only after the row has shown 0.5 s (`settled`). | `src/power.rs:276-292`, `:344-381`, `:532-549`, consts `:11-30` |
| Outcomes "show now / quiet indicator / expire" are undefined | WRONG in part. The outcomes exist, but nowhere in one place. **Show:** `takes` is true. **Wait:** plain notices of 3 s or more queue (at most 3). Up to 3 prayers queue ahead of them; any more fold into "More prayer times passed." One Water, one Eject and one Update always wait. A notice cut short re-queues with the time it had left. **Drop:** a plain notice under 3 s, a repeated line, a full queue, or a second Ask (its hook is told to ask in the terminal). There is no "quiet indicator" outcome. | `src/power.rs:395-442`, `:444-458`, `:526-536` |
| A requested timer ending should not disappear behind a headphone update | WRONG premise, real gap. A timer end does not use the notice row. It opens every *visible* notch on the Timer page for 10 s and chimes. **When a full-screen app hides the notch, only the chime happens,** and nothing is left to see afterwards. A Pomodoro phase notice uses `Mark::Timer`, which is not shown over full-screen apps either: only `Prayer` and `Notice` are. | `src/host.rs:2135-2157`, `src/host/dock_widgets.rs:22-57`, `src/timer.rs:68`, `src/host/notices.rs:485-499` |
| An old permission request must never become an actionable stale button | VERIFIED, with one small edge. The question holds for `ASK_SECS` (30 s), the same time the hook waits. A second question while one shows is refused and passed back. If the text doesn't fit at a monitor's scale, or no notch is visible, the question is passed back at once. Edge (UNVERIFIED): ROQA's 30 s starts after the hook's 30 s, so Allow can outlive the hook by the IPC delay. What a click in that gap does is unchecked. | `src/host/notices.rs:267-295`, `src/agent.rs:53`, `:417` |
| Keep microphone state independent of the queue | VERIFIED. The mic dot reads `dots.used().mic` and does not depend on the row. "Muted while in use" is a plain 4 s pill that can queue or drop like any other plain notice. | `src/host/adhkar.rs:44`, `src/host/notices.rs:452-472` |
| "Quiet until…" with exceptions | Absent, VERIFIED. No quiet or do-not-disturb state. ROQA reads only full screen (`QUNS_BUSY`, `QUNS_RUNNING_D3D_FULL_SCREEN` and the shell hook). Windows notification peeks probably follow Windows Do Not Disturb, because no banner means no uncloak event. Not checked live (UNVERIFIED). ROQA's own notices ignore Do Not Disturb. | `src/native_window.rs:783-789`, `src/toast.rs:1-5` |
| During sharing, suppress private text at the source | PARTLY. "Hide from screen sharing" keeps every ROQA window out of captures (`WDA_EXCLUDEFROMCAPTURE`). It is **off by default**. There is no share detection, and a Windows notification peek shows "App: Title, text". | `src/native_window.rs:61-87`, `src/settings.rs:273`, `src/settings_window/routes.rs:166`, `src/toast.rs:151-167` |
| Pending summaries stay in memory without bodies | PARTLY. Queued notices live in memory only and are never written to disk, which the AGENTS.md rule requires. They do hold the full text, notification bodies included. | `src/power.rs:265`, `src/toast.rs:1-5` |
| Never replay a burst when quiet ends | VERIFIED for today's queue. It is capped (3 plain, 3 prayers folded into one line), so a backlog cannot pile up. | `src/power.rs:24-30`, `:444-458` |
| (Constraint) Quiet dhikr notices use Beads and are dropped or held while full screen, locked or in a call | VERIFIED. Nudges and the random dhikr are dropped. Morning and evening adhkar are held up to 40 min. Friday and Sunnah extras use `Notice`, but they are dropped (not held) while blocked, so they never show over a full-screen app. | `src/host/adhkar.rs:30-58`, `src/host.rs` (`fire_prayer` → `fire_quiet`) |
| (Not in audit) **Download click target is a single slot** | **VERIFIED, bug.** `show_saved` calls `downloads::remember` (one `static LAST`), then shows the pill. If the pill queues and a second download arrives, `LAST` is overwritten. When the first pill finally shows, `target(text)` finds no match and a click silently opens nothing. | `src/downloads.rs:64-76`, `src/host/notices.rs:187-213` |
| (Not in audit) A row click on a Windows-notification Bell | VERIFIED, harmless. It shares `Extra::Bell` with downloads. The click runs `open_saved`, finds no target and only closes the row. | `src/host/notch_clicks.rs:304-306` |

## 3. Market notes

- **Windows Focus and Do Not Disturb** ([Notifications and DND](https://support.microsoft.com/help/10761), [Focus](https://support.microsoft.com/windows/how-to-use-focus-in-windows-11-cbcc9ddb-8164-43fa-8919-b9a2af072382)). Do Not Disturb lets alarms, reminders and chosen apps break through, and sends everything else to the notification center. A Focus session also pauses taskbar badges and flashing. Lesson: Windows already has the user's "quiet" switch. ROQA should follow it, not build a second one.
- **macOS Focus** ([Apple guide](https://support.apple.com/guide/mac-help/mchl74e8c77b/mac), [TidBITS](https://tidbits.com/2023/02/17/notifications-unexpectedly-silenced-blame-focus/)). Has a "Show notifications when mirroring or sharing the display" option, off by default: notifications are hidden while sharing unless you allow them. Lesson: hiding during sharing is the platform default there. In ROQA it is opt-in.
- **NotchNook / Alcove (macOS notch apps)** ([Digital Trends](https://digitaltrends.com/computing/macbook-notch-redeemed), [Alcove](https://sourceforge.net/app/alcove/mac/)). Live activities sit in the collapsed notch, and notifications expand it. Neither publishes a priority order. ROQA's written rules (guarded rows, queue caps, prayers first) are already more explicit than theirs. That is a strength to keep and to show.
- Where ROQA can differ: keep it predictable rather than configurable. Fixed, tested collision rules, plus following the user's existing Windows Do Not Disturb, beat a per-category settings maze.

## 4. Ranked proposals

None of these adds a thread or a polling timer. Every wait is one deadline in the host's single wait, as `adhkar.held` already does. Sizes are release-exe guesses.

**1. Download click target keeps the first writer (bug). H / S / non-UI / ~+100 B.**
- Turn `downloads::LAST` into a small bounded list keyed by line text. Keep at most `QUEUE + 1` entries, drop the oldest, and replace an entry only when the same text repeats. `target(text)` finds by text, as it does now. A cleaner alternative is to carry the path in the notice itself, but that changes `Extra` (it is `Copy`), so the list is smaller.
- Touches: `src/downloads.rs:64-76`, plus a unit test: remember A, remember B, `target(A)` still returns A's path.
- Perf: none.

**2. A timer that ends during full screen leaves one held line. H / S-M / UI (copy only) / ~+300 B.**
- In `refresh_timers`, if `take_done` fires while no notch is visible, set a `timer_missed: Option<Instant>`. When full screen ends (the path that re-shows notches), announce "Timer done at 10:24." as `Peek(Mark::Timer)` and clear the flag. Give up after the same 40 min as `HELD`. The chime is unchanged. Do not break through full screen: that is reserved for prayer and plain `Notice`.
- Touches: `src/host.rs` (`refresh_timers`, the full-screen-ended branch), or a small helper next to `host/adhkar.rs`'s hold. Host.rs has a no-growth ceiling: put the logic in a `host/` submodule.
- Perf: one `Option` field. No new deadline unless one is held.

**3. Write the rules down as one collision test. M / S / non-UI / ~0 B (test only).**
- One table-driven test in `power.rs` covering the audit's case: timer phase notice, download, Windows notification, agent Ask, prayer, arriving in different orders. Assert who shows, who waits and who drops. Add a doc comment above `takes` that lists the three outcomes (show / wait / drop) in plain words. This answers the audit's "define outcomes" without changing behavior.
- Touches: `src/power.rs` tests (the file is ~1,060 lines, so there is room).

**4. Follow Windows Do Not Disturb for ROQA's own low-value notices. M / M / non-UI / ~+0.5 KiB.**
- While Windows Do Not Disturb is on, drop plain peeks (device, keys, rain, agent status, downloads). Still show prayer, reminders (Snooze), water, Ask and Eject, which match Windows' "alarms and reminders break through". **Feasibility UNVERIFIED:** Windows has no documented API for the Do Not Disturb state. `SHQueryUserNotificationState` reports only full screen, presentation mode and quiet time. Reading the undocumented state (WNF or registry) is fragile. Spike first. If no stable source exists, cut this and do proposal 5 instead.
- Touches: `src/native_window.rs` (one query), `src/host/notices.rs::pill_with`.

**5. ROQA's own "Quiet for 1 hour". M / M / UI / +1-2 KiB.**
- One item in the notch or tray menu. While quiet, plain peeks drop. Prayer, reminders, water, Ask and timers still show. The end time is one deadline, and nothing replays when it ends (the queue cap already guarantees that). Only if 4 is not feasible.
- Touches: `src/host/menus.rs` (or `tray.rs`; the tray menu is the plain Windows menu, which is allowed), `src/host/notices.rs::pill_with`, one setting-free field.

**6. "Keep on Shelf" on the download notice (from module 04). M / M / UI / +1-2 KiB.**
- One file only (a "3 files saved." notice points to a folder, so it gets no button). Add `Extra::Saved`: plain, footer, one button, and **not** `guarded`, so a download never locks the row. A row click opens the file in its folder as today. The button ("Keep") calls the existing `add_shelf_files(&[path])`, then the notice retexts to "On the Shelf." Do proposal 1 first: the button needs the right path.
- Touches: `src/power.rs` (`Extra`, `footer`, `buttons`, `row`, `plain`, `mark`), `src/host/notices.rs::show_saved`, `src/host/notch_clicks.rs` (Primary part), the notice footer art in `graphics`. No new layout: the footer already draws one-button rows (Eject).

**7. "Fewer like this" on a plain peek. L / M / UI / +1 KiB.**
- A right-click on a peek offers to turn off that source's existing switch (device notices, downloads, agent status, rain), with Undo. This needs a map from `Mark` to its setting and a ROQA-owned menu. Later, after a live study shows which notices annoy people.

**Cut:** a notification archive or history (AGENTS.md: never save notifications; even an in-memory history grows the privacy surface). Per-app priority lists (Windows already has them). Replaying the queue after quiet. Automatic share detection (no reliable API; the existing switch is honest).

## 5. First slice

Proposal 1 alone.
- Done when: (a) `downloads::remember` keeps earlier entries, bounded by count, and replaces an entry only when the same text repeats. (b) A unit test remembers A, then B: `target(A)` and `target(B)` each return their own path. (c) A test with more than the bound shows the oldest dropped, not the newest. (d) `scripts\verify.ps1` passes, with the exe byte delta reported. (e) Optional live check on the second monitor: make the row busy with a Snooze reminder, save two downloads, Snooze; the first download pill opens the right file.

## 6. Design handoff

- **P2 "Timer done at 10:24."**: copy only, using the existing peek row and the `Timer` mark. No spec needed beyond a one-line addendum to `cook/design/notice-characters.md` (wording, ≤7 words, tabular time).
- **P5 Quiet for 1 hour** → `cook/design/quiet-hour.md`. The designer decides: where the item lives (notch menu or tray), how quiet shows at rest (a `Moon` mark on the closed pill? It must not be Lamp, which is not on the accent list), the end line ("Quiet ended." or nothing), and stills for rest-while-quiet and the menu.
- **P6 Keep on Shelf** → `cook/design/download-keep.md`. The designer decides: the button label ("Keep" vs "Shelf"), quiet or primary ink (the primary is the one accent action, so is Keep primary or is the row click?), the confirmation line, and stills: arrival, hover, after Keep. Spacing follows `notch-spacing.md` and `spacing-system.md`; do not re-spec it.
- **P7** needs a menu spec only if it is approved later.

## 7. Owner decisions

1. Should a timer that ends during a full-screen app show "Timer done" once full screen ends? **Recommend yes.** The chime alone is easy to miss.
2. Should a timer break through a full-screen app the way prayer does? **Recommend no.** Holding it until the app ends is enough, and a presentation stays clean.
3. Should ROQA's small notices follow Windows Do Not Disturb, if there is a stable way to read it? **Recommend yes**, and otherwise have no quiet mode at all until people ask for one.
4. Should "Hide from screen sharing" be on by default? It hides all of ROQA from recordings, including when the owner wants to show it off. **Recommend keep it off**, and mention it once in first use instead (module 01 owns that).
5. "Keep on Shelf" on the download notice: build after fixes 1 and 2? **Recommend yes, third.**

## 8. Decision log

- plan-ceo-review: the audit ranks "define three outcomes" first. The code already has them (show, wait, drop), so I demoted it to a test plus a doc comment (P3) and put the two real failures first: a lost download target and an invisible timer end. Took the "fix upstream" option for P1: the shared slot in `downloads.rs`, not the click handler.
- plan-ceo-review: cut the "quiet indicator" outcome as a new UI state. The only case found where it is needed (the timer under full screen) is solved by a held line, the same pattern as the held adhkar.
- plan-eng-review: no thread, no polling. P2 and P5 each add at most one deadline to the existing host wait. P2's logic goes in a `host/` submodule because `host.rs` has a no-growth ceiling. P4 is gated on a feasibility spike: no documented Windows API for the Do Not Disturb state.
- plan-eng-review (rust-best-practices): P6 keeps `Extra: Copy` by adding a unit variant, and the path stays in `downloads.rs`. P1 uses a bounded `Vec`, not a map: at most 4 entries, so a linear scan is fine.
- plan-design-review: no new accent use. A quiet state's mark must not use Lamp (not on the accent list). Copy follows voice rules (≤7 words, no exclamation marks). Spacing excluded per brief.
- Kept AGENTS.md constraints as given: shared-slot rule (P1 enforces it), quiet dhikr gating (untouched), full-screen reveal limited to `Prayer` and `Notice` (P2 holds rather than reveals). No proposal reopens a hard rule.
- Did not run ROQA, builds or captures (brief). Do Not Disturb inheritance for Windows notification peeks and the late-Allow edge stay UNVERIFIED.

## Owner answers (owner asleep, Chief auto-accepted recommendations 2026-12-14)
1 yes, 2 no, 3 yes if a stable read exists (spike first; else no quiet mode), 4 keep off, 5 yes, third. Build order: P1 download target, P2 held "Timer done", then P6.
