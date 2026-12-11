# Adhkar nudges: plan (investigation, 2026-12-11)

Status: plan only. Nothing built. UI is touched (one notice mark, one Settings card), so AGENTS.md's design-first rule applies: a designer worker writes the final spec and stills before an implement worker starts.

## What already exists (reuse, do not rebuild)
- `Kind::Dhikr` in `prayer_tab.rs`: a silent notice 5 min after each of the five prayers (setting `dhikrnudge`, "Daily practice" card). Plain notice, queues behind a busy row, no sound.
- `dhikr.rs`: the tasbih counter and phrases (Latin letters only). The Dhikr tab is optional and off by default.
- `water.rs` + `refresh_water` (`host/notices.rs`): the model for a periodic nudge: one deadline, active hours, no timer, no thread, a pure `wait_secs`.
- Notice row (`power.rs`): `announce`, `Extra::Peek(Mark)`, two-line text (`"Time for water\n..."`), queue cap 3.
- Gates that already exist: `native_window::shell_fullscreen`, session `LOCKED`, the mic-in-use state (`privacy.rs`).

## Three parts
1. **Morning adhkar**: once a day, after Fajr. New `Kind::Morning` (20 min after Fajr, so it never lands on the adhan notice).
2. **Evening adhkar**: once a day, after Asr. New `Kind::Evening` (20 min after Asr, well before Maghrib).
   Both ride the existing prayer schedule (`prayer_tab::events`, `fire_prayer`), so they need a place and Prayer reminders on, like every other extra. The setting row says so. When on, they replace the generic "after prayer" nudge for Fajr and Asr only (merge, never two notices minutes apart).
3. **Random dhikr**: N a day (Off, 2, 4, 6; default Off) at random times. Not tied to prayer, so it works with no place. Water-style: `dhikr_due: Option<Instant>`, one deadline, no polling.

## Making "random" feel gentle
- Active hours fixed 9 to 21 (no setting; add one only if asked). Split into N equal bands, one slot per band at a seeded point in the band's middle 80%. Spacing is guaranteed, so two never land close together, yet it still feels random.
- Seed = date number + slot index through a small integer hash (no rand dependency). Restart or sleep never reshuffles the day; slots already past are simply gone.
- Keep out 10 min either side of any prayer time when a place is set (never collides with an adhan or heads-up).
- Phrase pick: same hash, never the same as the last one shown.

## Never invasive
- Always silent. No sound option.
- A random dhikr is dropped, never queued, when the row is busy, a full-screen app runs, the session is locked or the mic is in use (a call). Dropping beats showing late and stacked.
- Morning and evening are held instead of dropped: they retry once at the next full-screen or mic clear, until 40 min after their start, then give up.
- Peek row only (the compact line; never opens the panel, never takes focus). It must NOT use `Mark::Notice` or `Mark::Prayer`: those two call `reveal_over_apps` and show over a full-screen app. Note: the existing `Kind::Dhikr` nudge uses `Mark::Notice`, so it does show over full-screen apps today. Worth fixing by moving it to the new mark.
- Late wake: a slot more than 5 min stale after sleep is skipped.
- Click on the notice opens the Dhikr tab when it is on (same as the existing nudge). No buttons, no Snooze, no counters, no streaks.
- Voice: line 1 the phrase, line 2 the meaning in 7 words or fewer, no exclamation marks.

## Work list (about 10 files, +~2.5 KB exe)
| File | Change |
|---|---|
| `dhikr.rs` | phrase list (about 16), pure `slots(day, n)`, `pick(day, i, last)`, tests |
| `prayer_tab.rs` | `Kind::Morning`, `Kind::Evening`, in `events` and `notice`, replace Fajr/Asr Dhikr when on |
| `settings.rs` | `adhkar_morning`, `adhkar_evening` (bool), `dhikr_random` (0, 2, 4, 6); keys, parse, write, clamp, tests |
| `settings_window/{routes,muslim}.rs`, `backup.rs` | one card "Adhkar" with 3 rows, backup labels |
| `host/notices.rs`, `host.rs` | `refresh_dhikr` beside `refresh_water`, `dhikr_due` field, gate check, join the wait `min()` |
| `power.rs`, `graphics/notice_footer.rs` | `Mark::Beads` reusing the existing bead-ring glyph (no new art) |
| README, AGENTS.md note, FEATURES_TO_ADD | same-commit docs |
Tests: slots stay in hours, spaced, outside prayer keep-outs, stable across restart; no repeat phrase; settings round trip and clamp; Morning/Evening events exist once a day and replace only Fajr/Asr nudges; gates drop a random one and hold a morning one.
Performance: no new thread, timer or poll; one more deadline in the existing wait. Within priority 1.

## Owner decisions (2026-12-11)
1. Arabic script, in a decent font. System font only (BRAND.md: no font files). Candidates that ship with Windows 11: Sakkal Majalla, Arabic Typesetting, Traditional Arabic, with Segoe UI as fallback. Designer picks by looking at stills on the notch row, at 100% and 150% scaling.
2. Phrase list: owner accepted; use only well-known authentic dhikr, each tagged with its source in a code comment.
3. Morning and evening anchored to prayer times (as planned).
4. Both: the nudge and a reading page. The page lists the morning or evening adhkar with a counter per item (reuse `dhikr::Count` rules), opened by clicking the notice or from the Dhikr tab. Needs the design-first spec; count and progress only, never text history.

## Not done
The full /autoplan pipeline (CEO, design, eng review with outside voices) was not run: no plan file existed for it to review, and its snapshot tooling was not started. This file is the plan it would review.
