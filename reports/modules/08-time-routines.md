# 08. Time and routines | Set an intention, then finish or reschedule

## 1. Verdict

The audit leads with "Focus changes the environment". The bigger risk today is quieter: across a quit, crash or update Restart, ROQA forgets what time work you had going. A timer that ran out while ROQA was off is dropped without a word, a Pomodoro phase comes back as a plain timer and its cycle ends, and a paused timer disappears (`src/timer.rs:177-203`, `:79-80`, `src/host.rs:2697`, `:2752`). Reminders already survive and show late.
Most important change: **nothing ends silently.** A timer that ran out while ROQA was off leaves the existing "Timer done at 3:30 pm." line. Next, store the Pomodoro phase and paused remainders.

## 2. Audit claims checked

This is a static read of HEAD `62f9844` plus the uncommitted edits in the shared checkout. Nothing was built and nothing ran live.

| Claim | Finding | Evidence |
|---|---|---|
| Timer combines presets, Focus, Remind and Stopwatch | VERIFIED. When idle the page shows presets of 5, 10, 15 and 25 min, then Focus, Stopwatch and Remind. While a countdown runs, only its own controls show. | `src/timer.rs:44-64`, `src/graphics/tab_art.rs:647` |
| The screen emphasizes duration before intention | VERIFIED. Focus has no label, and only the reminders take words (`remind::parse`). | `src/timer.rs:44-50`, `src/remind.rs:19` |
| Water has separate tracking and reminders | VERIFIED. There is one deadline to the next slot inside the active hours, and the count resets at midnight. | `src/water.rs:27-61`, `src/host/notices.rs:689-715` |
| Snooze already exists | VERIFIED for both. A reminder snoozes 10 min as a new reminder. Water snooze moves the one deadline 10 min, never past the next slot. | `src/host/notices.rs:503-530`, `:681-686`, `src/water.rs:49-56` |
| (Rec 2) Reminders need a visible due time and a place to review and cancel | MOSTLY THERE. The idle Timer page lists reminders with time, words and a cancel cross. The dock Calendar lists each day's reminders. **Gaps:** (a) the Timer page shows only the clock time, so a reminder for tomorrow at 9:00 reads "9:00" with no day; (b) it shows 3 rows (`REMIND_ROWS`) but up to 5 wait (`MAX`), so the 4th and 5th can't be seen or cancelled there; (c) the list hides while any countdown runs. Editing is cancel then add again. | `src/host.rs:290-300`, `src/layout.rs:922`, `src/remind.rs:9`, `src/host/notch_clicks.rs:683-708`, `src/host/dock_widgets.rs:905-965` |
| (Rec 2) Does quitting lose reminders? | WRONG premise. They are stored in the store as wall-clock expiries. A reminder that came due while ROQA was off shows at the next start. | `src/remind.rs:118-122`, `:159-164`, `src/host/notices.rs:313-315` |
| Timers persist | PARTLY. Running countdowns are stored as expiries and come back. **Not stored:** the full length (the progress capsule restarts empty), the Pomodoro tag (`tag` "not stored: after a restart it is a plain timer"), a paused plain timer (`pages.held`) and a paused Pomodoro (`pomo.left`). | `src/timer.rs:73-81`, `:343-349`, `src/store.rs:36`, `:281`, `src/host.rs:2697`, `:2752` |
| (Not in audit) A timer that ended while ROQA was off | **Finding.** Restore drops it on purpose: "nothing announces a timer that ran out while ROQA was not running." Reminders do the opposite. The update flow restarts ROQA by design, so this is reachable without a crash. | `src/timer.rs:177-179`, `src/update.rs:4`, `:708` |
| Simultaneous timers | VERIFIED. At most 3 countdowns, plus one stopwatch. Only one plain timer can be paused at a time ("One timer is already paused."). | `src/timer.rs:12`, `src/host.rs:2740-2755` |
| Sleep behaviour | PARTLY VERIFIED. On resume (`WM_POWERBROADCAST`/`PBT_APMRESUMEAUTOMATIC`) the host keeps each countdown's remaining time and moves its stored expiry. Water and prayer recompute from the clock, and reminders compare with the wall clock, so they fire after sleep. **UNVERIFIED:** whether Rust's `Instant` (QueryPerformanceCounter) counts time asleep. If it does, a timer due during sleep ends on wake. If not, a kitchen timer silently pauses across sleep while a reminder does not. A live test is needed. | `src/host.rs:3720-3735`, `src/native_window.rs:1053`, `src/remind.rs:1-3` |
| (Rec 1) Focus quiets anything | ABSENT. Pomodoro is only a tagged countdown, and no notice rule reads it. ROQA has no quiet state yet. Module 05 P5 "Quiet for 1 hour" was accepted as its third build. | `src/pomo.rs:1-2`, `src/power.rs:344-381`, `reports/modules/05-attention.md:101-102` |
| (Rec 3) Don't stack missed water nudges | VERIFIED. One Water notice waits at most. A queued one that no longer applies (reminders off, goal met) is dropped before it shows. | `src/host/notices.rs:739-745`, module 05 table |
| (Rec 3) Undo after logging water | PARTLY. The Water card has a minus (`WaterRemove`). The notice's Drink answer ("One more glass") has no undo. | `src/host/dock_widgets.rs:760-777`, `src/host/notices.rs:656-680` |
| (Rec 3) Water waits for a break within a window | ABSENT. Nudges fire on fixed slots, Pomodoro or not. | `src/water.rs:27-42` |

Performance today fits priority 1. Timers, reminders, water and the stopwatch each give one deadline to the host's single wait. A seconds tick runs only while a notch is expanded (`src/timer.rs:334-340`). There is no thread.

## 3. Market notes

- **Windows Focus sessions** (Clock app). A session turns on Do Not Disturb and stops taskbar flashing, with optional breaks set at the start. If DND was already on, it stays on after the session: it restores only what it changed ([Microsoft](https://support.microsoft.com/windows/focus-stay-on-task-without-distractions-in-windows-cbcc9ddb-8164-43fa-8919-b9a2af072382), [tips](https://www.microsoft.com/en-us/windows/tips/focus-sessions)). Lesson: "restore only what the session changed" is the platform rule, so ROQA's Focus should borrow a quiet state, never flip a stored setting. There is no public API to start a Windows Focus session or read DND (module 05 found the same).
- **Session** (Mac Pomodoro). It asks for an intention at the start, blocks distracting sites and apps, and restores them on break or end. People single out the intention field in reviews ([App Store](https://apps.apple.com/us/app/session/id1521432881)). Lesson: intention matters to its users, but it is a paid app built around Focus. ROQA's Focus is one tile among many.
- **Stretchly** (break reminders). Postpone once, then skip. "Natural breaks" pause reminders while you are idle, found by polling idle time every 2 s ([GitHub](https://github.com/hovancik/stretchly)). Lesson: "wait for a break" usually means polling, which ROQA forbids. ROQA already knows when a break happens without polling: the Pomodoro phase change.

Where ROQA can be different: time state that never silently disappears, and routines that know about each other (water waits for the Pomodoro break) with no extra watching.

## 4. Ranked proposals

None of these adds a thread, polling or an idle timer. Sizes are release-exe guesses.

**1. A timer that ran out while ROQA was off leaves one line. H / S / non-UI (existing copy) / ~+200 B.**
- `Timers::restore` also returns the latest expiry that passed within the last 40 min (`timer_held::HELD`). At start-up the host sets `timer_held` to that end's local time, and the existing gate shows "Timer done at 3:30 pm." when nothing blocks it. Older ends stay dropped, as today. No chime: ROQA was off when the timer ended.
- Touches: `src/timer.rs` (`restore`, plus a test), `src/host.rs:1712` (one line, at the no-growth ceiling: put the setter in `host/timer_held.rs`).
- Perf: none (start-up only). Risk: a timer that ended just before an update Restart shows its line twice. Avoid this by giving the restored line only to an end later than the stored write.

**2. Pomodoro and paused timers survive a restart. H / M / non-UI / ~+1 KB.**
- Store the phase and count on the timer line (`timer=<expiry>,<f|s|l>,<done>`) and the paused remainders (`pomo.left`, `pages.held`) as `held=` lines. Old lines without the suffix still parse as plain timers, so backups load unchanged.
- Touches: `src/store.rs` (parse and write), `src/timer.rs` (restore the tag, `Timer` keeps `total`), `src/host.rs` start-up, `src/backup.rs` key list if it lists store keys. Tests: a store round trip, plus "an old line is still a plain timer".
- Perf: none. Risk: the store format moves forward only. An older ROQA reading a new line must skip the suffix. `value.parse::<u64>()` fails on `1800,f,2`, so this needs a one-version check (owner decision 2).

**3. Reminder rows say the day and show all of them. M / S / UI (copy plus a row cap) / ~+300 B.**
- A reminder that is not today reads "Tomorrow 9:00" or "Tue 9:00". Reuse `widgets::date_label` as `set_reminder` already does. Raise the Timer page's rows from 3 to `remind::MAX`, or show "+2 more" that opens the Calendar. The designer picks.
- Touches: `src/host.rs:290-300` (`reminder_rows`), `src/layout.rs` (`REMIND_ROWS`, `reminders_height`), `src/graphics/tab_art.rs:703`.
- Perf: none.

**4. Water waits for the Pomodoro break. M / S / non-UI / ~+200 B.**
- While a Focus phase runs, a due Water notice is queued, not shown. It shows when the phase ends, beside "Short break". If the next slot comes first, it is replaced: still one notice, never two. This uses the existing one-Water queue and `water_live` drop.
- Touches: `src/host/notices.rs` (`refresh_water`, `promote_notice`), reading `timers.view().tagged` and `pomo.phase`.
- Perf: none (it reacts to the existing phase-end event). Risk: a 120-min Focus phase delays water a long time. Cap the hold at one interval, then show it anyway.

**5. Focus borrows ROQA's quiet state. M / S once module 05 P5 exists / UI (one mark) / ~+300 B.**
- While a Focus phase runs, plain peeks drop under module 05's rules: prayer, reminders, water (by P4), Ask and timers still show. Nothing is stored and nothing replays. The quiet ends with the phase, on pause, Skip or Cancel. That is the audit's "restore only what the session changed" with nothing to restore. Default off, with a switch on the Pomodoro settings route.
- Depends on module 05 P5. Do not build a second quiet state.
- Touches: `src/power.rs` (the quiet predicate also reads "focus running"), `src/settings.rs` (one bool), `src/settings_window/routes.rs`.

**6. Undo on the Drink answer. L / S / UI / ~+300 B.** The "One more glass" line gets a quiet Undo that calls `WaterRemove`. Low, because the card's minus already covers it.

**Cut or deferred:** an intention label before Focus (Session's strength, but it is a new text input on a notch with no keyboard focus; see module 07). Reminder editing (cancel then add again is enough). Idle-based natural breaks (needs polling). Starting Windows Focus or reading DND (no public API). More than 3 timers.

## 5. First slice

Proposal 1, a held line for a timer that ended while ROQA was off.
Done when:
- (a) `Timers::restore` returns the newest expiry with `wall - 40 min < expiry <= wall` as a separate value. Future expiries restore as today.
- (b) Unit tests: one expiry 5 min ago gives `Some(it)` and no running timer. One 41 min ago gives `None`. A mix keeps the running one and reports the expired one.
- (c) At start-up the host sets `timer_held` from it through a helper in `host/timer_held.rs`. `host.rs` does not grow past its ceiling.
- (d) The line is the existing "Timer done at 3:30 pm." with `Mark::Timer`, no chime, and is held while full screen or locked.
- (e) `scripts\verify.ps1` passes. Report the exe byte delta.
- (f) Live check on the second monitor with `run.ps1 start -Test`: start a 1 min timer, quit, wait 90 s, start, and the line shows once.

## 6. Design handoff

- **P1:** no design work. It reuses module 05's copy and mark.
- **P3 → `cook/design/reminder-rows.md`.** The designer decides the day wording ("Tomorrow 9:00" vs "Tue 9:00", tabular numerals, ≤7 words with the label), whether the page grows to 5 rows or shows "+2 more" into the Calendar, and whether reminders show while a countdown runs. Stills: idle with 1, 3 and 5 reminders, plus a tomorrow row. Spacing follows `spacing-system.md`; do not re-spec it.
- **P5 → an addendum to module 05's `cook/design/quiet-hour.md`.** It covers how a Focus-driven quiet shows at rest (same mark as Quiet for 1 hour, not Lamp) and the Pomodoro settings switch row ("Quiet ROQA during focus").
- **P6:** a one-line addendum to the water notice spec (`cook/design/water-reminder.md`): the Undo label, in quiet ink, not primary.

## 7. Owner decisions

1. Should a timer that ran out while ROQA was closed say so once when ROQA starts, within 40 minutes? **Recommend yes.**
2. May the store's timer line carry the Pomodoro phase, so an older ROQA would skip those timers after a downgrade? **Recommend yes.** Downgrades are rare, and the timer is only lost, never misread.
3. Should water reminders wait for your Pomodoro break? **Recommend yes**, held at most one interval.
4. Should Focus quiet ROQA's small notices (prayer, reminders and timers still show)? **Recommend yes, off by default**, built only after module 05's quiet mode.
5. Should Focus ask for an intention ("what are you working on")? **Recommend no for now.** It needs typing in the notch, which ROQA lacks.

## 8. Decision log (auto-decided, owner asleep)

- plan-ceo-review: demoted the audit's rec 1 (Focus changes the environment) below persistence. Lost or silently changed time state breaks "one understandable result per event", the audit's own test. Rec 2 is mostly built, so I kept only its real gaps (day label, rows 4-5). Did not re-propose module 05's held "Timer done" line or module 06's reminder time in the idle line; P1 reuses the first.
- plan-ceo-review: picked "reuse module 05's quiet state" over a Focus-only quiet, so there is one source of truth. Cut idle-detected breaks (polling). Deferred intention text.
- plan-eng-review (rust-best-practices): P1 returns the missed expiry from the pure `restore`, keeping host glue to one call and the logic unit-tested. P2 keeps the old store line parseable (additive suffix), and a test asserts it. Avoid `unwrap` in parsing; skip bad suffixes as `store.rs:708`'s test does for bad values.
- plan-eng-review: `host.rs` is at its no-growth ceiling, so new host logic goes in `host/timer_held.rs` and `host/notices.rs`.
- plan-design-review: no new accent use. Copy is ≤7 words with no exclamation marks. Spacing excluded per brief.
- Sleep behaviour of countdowns left UNVERIFIED (depends on QPC counting suspend). Listed as a live test, not a proposal.
- No proposal reopens an AGENTS.md hard rule.

## Owner answers (owner asleep, Chief auto-accepted 2026-12-14)
All section 7 recommendations accepted. Build order: first slice (timer that ended while ROQA was off, existing "Timer done at" line, within 40 min), then stored Pomodoro phase and paused timers (a timer's end time and phase only, never copied text or notices), then reminder day wording. Water-wait-for-break and Focus quiet mode deferred.
