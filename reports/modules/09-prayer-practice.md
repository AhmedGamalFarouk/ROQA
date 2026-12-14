# 09. Prayer and practice | Earn trust in the time, then support the routine

## 1. Verdict

The audit asks for "Why this time?". The bigger trust gap is simpler: **Asr is wrong for every Hanafi user, and nothing in Settings can fix it.** The engine already computes Hanafi Asr (`src/prayer.rs:187`), but the host always passes `hanafi: false` (`src/host/notices.rs:545`), and the fine-tune is capped at 30 minutes (`src/settings_window/routes.rs:728`) while the Hanafi gap is often 40 to 80 minutes. For Hanafi users (most of South Asia, Central Asia and the Balkans) Asr fires early every day.
Most important change: **one "Asr" choice (Standard / Hanafi) in the Prayer settings, off by default.** It is a stored flag and a combo row. After that, show the basis of the times (place, method, Asr rule) on the page.

## 2. Audit claims checked

Static read of HEAD `850bafd` plus the uncommitted edits in the shared checkout. Nothing was built or run.

| Claim | Finding | Evidence |
|---|---|---|
| Calculation methods, minute adjustments, Ramadan, Friday, tracking and adhkar are deep | VERIFIED. 9 methods; a shift per prayer of -30 to +30 min; Ramadan (Imsak, Suhoor, Iftar sound, fasting tick); Friday (Jumu'ah, Kahf); Sunnah (Tahajjud, Duha, Monday/Thursday and White-day fasts, Eid and Arafah); dhikr nudge; tracking; morning, evening and random adhkar. | `src/prayer.rs:38-48`, `src/settings_window/routes.rs:582-776` |
| (Not in audit) Hanafi Asr | **Finding: missing.** The math supports it, but no setting reads it: every caller passes `false`. The local wish list (`FEATURES_TO_ADD.md:102`) wrongly says "Hanafi Asr" already exists (and "4 methods"; there are 9). | `src/prayer.rs:123`, `:187`, `src/host/notices.rs:545` |
| The page highlights the next prayer but not the basis for its time | VERIFIED. `prayer_tab::View` holds the next prayer, countdown, Hijri date, rows, sun and fasting strip; no place, method or Asr rule. Settings says only "Worked out here from your Weather location." and never names the city. | `src/prayer_tab.rs:486-506`, `src/settings_window/routes.rs:589-593` |
| Preview the next times before saving | ABSENT. The shift rows are bare number edits ("Minutes, -30 to 30.") with no resulting time. | `src/settings_window/routes.rs:725-750` |
| Distinguish prayer start from congregation (iqama) time | VERIFIED absent. No iqama concept anywhere. The shifts are labelled "Time adjustments", so ROQA does not pretend they are iqama. | grep `iqama\|congregation`: no hits in `src` |
| Compare with a trusted timetable | ABSENT. | n/a |
| Separate "Tell me when" from "Help me practice" | MOSTLY THERE (audit premise partly WRONG). Settings already splits into Reminders, Ramadan, Friday, Sunnah, Daily practice and Adhkar cards; tracking, the counter (Dhikr tab) and the adhkar reading are independent switches. | `src/settings_window/routes.rs:586-713` |
| Resume interrupted reading without streaks | VERIFIED. Each item's count is kept for the local day and reading reopens at the first unfinished item. No streaks exist; tracking keeps 7 days, "Kept on this PC". Edge: counts reset at local midnight, so evening adhkar read after midnight starts fresh. | `src/dhikr.rs:378-389`, `:452-463`, `src/tracking.rs:7` |
| Preview what Ramadan or Friday adds | PARTLY. Captions say what each adds ("Adds Imsak and Iftar.", "Before the prayer, on Fridays."); no preview of the actual times. | `src/settings_window/routes.rs:616-648` |
| Hijri date and its correction | VERIFIED. Windows Umm al-Qura calendar, adjustable -2 to +2 days; Ramadan, White days and Eid follow the adjusted date. | `src/prayer_os.rs:72-109`, tests `:225-284` |
| Quiet dhikr notices use `Mark::Beads`, held or dropped while full-screen, locked or mic in use | VERIFIED. Morning and Evening are held 40 min and retried each pass; the nudge and random dhikr are dropped. | `src/host/adhkar.rs:30-58`, `:96-107` |
| (Not in audit) Other quiet extras while blocked | **Finding.** Jumu'ah, fast-tomorrow, White days, Arafah, Eid eve and Eid are `quiet()` too, and the gate **drops** them while full-screen, locked or on a call. A full-screen film at Isha loses "Fast tomorrow"; a call on Friday loses the Jumu'ah heads-up. | `src/prayer_tab.rs:107-110`, `src/host/adhkar.rs:30-36`, `src/host/notices.rs:17-19` |
| (Not in audit) Umm al-Qura in Ramadan | **Finding.** Umm al-Qura's Isha is always Maghrib + 90 min; the official rule is 120 min in Ramadan. Saudi users in Ramadan see Isha 30 min early. | `src/prayer.rs:77` |
| (Not in audit) High latitudes | VERIFIED. Fajr and Isha fall back to an angle-based share of the night; polar days show "No prayer times for this place today". | `src/prayer.rs:191-209`, `src/prayer_tab.rs:717` |
| Prayer may show over full-screen | VERIFIED. Prayer, Suhoor, Imsak, Iftar play their sound, can pause media and appear over a full-screen app. | `src/host/notices.rs:11-40` |

Performance fits priority 1: the day's events are computed once per date and change, then one deadline joins the host's single wait (`refresh_prayer`, `refresh_dhikr` in `src/host.rs:4321-4323`). No thread, no polling.

## 3. Market notes

- **Muslim Pro.** Asr method (Shafi'i / Hanafi) is a first-level choice under Prayer Settings once "App Recommended" is off ([help](https://support.muslimpro.com/hc/en-us/articles/48958614741785-Setting-prayer-times-using-different-Asr-calculation-method)). Every mainstream app treats the Asr rule as a separate axis from the method; Al-Adhan even shows the other Asr time inside the Asr details ([App Store](https://apps.apple.com/qa/app/id6475015493)). Lesson: ROQA is the outlier here.
- **MAWAQIT.** Times and iqama come from the mosque's own timetable, set by the imam ([App Store](https://apps.apple.com/us/app/id1460522683)). Other apps follow a mosque through it. Lesson: iqama is a network product; ROQA has no backend and should not fake it with shifts.
- **Umm al-Qura libraries and AlAdhan.** Isha 90 min after Maghrib, 120 min in Ramadan ([AlAdhan methods](https://aladhan.com/calculation-methods), [praytimes.org](https://praytimes.org/docs/methods), [umm-alqura library](https://packagist.org/packages/ihsan/umm-alqura-prayer-times)).
- **Sunnah Helper** lists Asr madhab, high-latitude rule and per-prayer adjustment as basics ([App Store](https://apps.apple.com/app/id1524690729)).

Where ROQA can be different: phone apps fight background limits (MAWAQIT reviews complain notifications stop). ROQA lives on the desktop, never sleeps its alerts and already holds what matters through full-screen. It can be the calm, correct desktop companion; correctness of the basics is the price of entry.

## 4. Ranked proposals

None adds a thread, polling or an idle timer. Sizes are release-exe guesses.

**1. Asr rule: Standard / Hanafi. H / S / UI (one combo row, existing pattern) / ~+400 B.**
- `Settings` gains `asr_hanafi: bool` (default false, so nothing changes for anyone today). `prayer_params` passes it (`src/host/notices.rs:545`). Store key `asr=hanafi`, added to the backup key list next to "Prayer fine-tune" (`src/backup.rs:822`). A `Kind::Combo` row "Asr time" with "Standard" and "Hanafi" in the Reminders card after "Prayer method", mapped through `muslim::rows/show/choose` like `JUMUAH`.
- The events key already includes method and fine-tune (`src/host.rs:1657`); add the flag so a change recomputes today's reminders.
- Also fix the other `hanafi: false` constructions only if they are host paths (the four in `prayer_tab.rs` are tests).
- Perf: none. Risk: none for current users (default off). Test: `cairo_hanafi_asr` already proves the math; add a store round trip and a rows-map test like `the_rows_map_to_settings_and_back`.

**2. Hold, not drop, the date-bound extras. H / S / non-UI / ~+300 B.**
- `gate()` returns `Hold` for Jumu'ah, Fast, White, Arafah, EidEve and Eid as well as Morning and Evening. Keep dropping the dhikr nudge, random dhikr, Kahf, Duha and Tahajjud (they are invitations, not facts).
- The held slot is one `Option` today. Shared-slot rule: a later writer must never replace an earlier one. Make it a small queue (at most a few entries, oldest first) of `(Kind, text, until)`; Jumu'ah gives up at Dhuhr, the others after `HELD`.
- These still show with `show_notice` (not Beads), exactly as today when unblocked.
- Touches: `src/host/adhkar.rs` (`gate`, `Adhkar.held`, `refresh_dhikr`, the test). Perf: none; retried on the host's existing pass.

**3. Umm al-Qura Isha is 120 min in Ramadan. M / S / non-UI / ~+150 B.**
- `Params` gains `ramadan: bool`, set from the adjusted Hijri month (the same source `ramadan_on` reads); `day()` uses 120 for `Method::UmmAlQura` when it is set. Qatar keeps 90.
- Touches: `src/prayer.rs` (`Params`, `day`, a test), `src/host/notices.rs:535-548`, test constructors. Perf: none.
- Risk: Ramadan detection follows the Hijri adjustment; that is the user's own setting, so it matches what they expect.

**4. "Why this time": the basis on the page and in Settings. M / S-M / UI / ~+600 B.**
- A quiet line on the Prayer page, e.g. "Cairo · Egyptian · Asr standard", and the same words as the Reminders caption in Settings instead of "Worked out here from your Weather location." Data already exists (`weather.place`, `settings.prayer_method`).
- Touches: `src/prayer_tab.rs` (`View` gains `basis: String`), `src/graphics/tab_art.rs` (Prayer page), `src/tabs.rs:339`, Settings caption (dynamic caption support needs checking in `settings_window.rs`).
- Perf: none; built with the view.

**5. Shift rows show the result. M / S / UI / ~+400 B.**
- Each "Fajr shift" caption reads today's resulting time ("Today 4:52") and updates as the number changes. That is the audit's "preview before saving" at the smallest size, and it doubles as the compare-with-timetable check.
- Touches: `src/settings_window/routes.rs` captions, the settings bridge (needs today's times from the host). Designer decides wording.

**6. More methods. L-M / S / non-UI (list grows) / ~+200 B.**
- Append keys only (stored by key): Dubai (18.2/18.2), Singapore/JAKIM/Kemenag (20/18), France UOIF (12/12), Moonsighting Committee (seasonal; skip unless asked). Values must be checked by a knowledgeable reviewer before shipping.

**Cut or defer:** iqama times and mosque timetables (needs a network source like MAWAQIT; reopens nothing but adds a dependency and a privacy question: defer), a "compare with a timetable" tool (proposal 5 covers the real need), streaks (none today; keep it that way).

## 5. First slice

Proposal 1, Asr rule.
Done when:
- Settings › Prayer › Reminders shows "Asr time" with "Standard" and "Hanafi"; Standard is the default and a fresh store keeps today's times exactly.
- Choosing Hanafi moves today's Asr on the Prayer page, the dock card and the next Asr reminder without a restart (events recomputed).
- The choice survives restart and is in a backup; an old backup without the key loads as Standard.
- Tests: store round trip, rows map, and a host-free check that the params flag reaches `prayer::times`.
- `verify.ps1` passes; byte delta reported. `FEATURES_TO_ADD.md:102` corrected (Hanafi now true, 9 methods).

## 6. Design handoff

- **P1 Asr row:** no designer spec needed beyond wording; it reuses the combo row. Designer only confirms label "Asr time" and rows "Standard", "Hanafi" (brand voice, sentence case). Recommended: skip a full spec, note it in `cook/design/muslim-features.md`.
- **P4 basis line:** `cook/design/prayer-basis.md` plus stills on Classic and Light: where the line sits on the Prayer page (under the Hijri date or replacing it on hover), its ink (secondary, never Lamp), what shows while "Finding your location…", truncation of long city names, and the Settings caption wording. Must respect `cook/design/spacing-system.md` as is; do not re-plan spacing.
- **P5 shift previews:** spec note in the same file: caption format, what shows with no place set, and live update while typing.

## 7. Owner decisions

1. Add an Asr choice (Standard / Hanafi), default Standard? **Recommend yes.** It fixes a daily wrong time for Hanafi users at almost no cost.
2. Should Jumu'ah, fast-tomorrow and Eid notices wait out a full-screen app or call instead of being lost? **Recommend yes, wait** (like morning and evening adhkar). The dhikr nudges stay dropped.
3. Use the 120-minute Ramadan Isha for Umm al-Qura? **Recommend yes**; it is the official rule.
4. Show "city · method · Asr rule" on the Prayer page? **Recommend yes, after 1-3**, through the designer.
5. Mosque iqama times? **Recommend no for now**: needs an online source.

## 8. Decision log (auto-decided, owner asleep)

- CEO review mode: took "selective expansion" (hold scope, cherry-pick fixes found in code). Re-ranked the audit: Hanafi Asr and dropped date notices beat "Why this time?" because they are wrong results, not missing explanations.
- Eng review: chose a plain `bool` over an enum for the Asr rule (two values, matches `Params.hanafi`); no new abstraction.
- Held-notice queue: chose a small bounded queue over a second `Option` field to obey the shared-slot rule.
- Default for Hanafi: Standard, so no existing user's times change silently.
- Did not auto-default Hanafi for Karachi or Diyanet: practice varies by country and mosque; a guess would be a silent change.
- Design review: P1 needs no spec (existing row pattern); P4 and P5 go to the designer.
- Methods list (P6): values need a knowledgeable reviewer, per the audit's "have knowledgeable users review wording".

## Owner answers (owner asleep, Chief auto-accepted 2026-12-14)
1 yes, Asr choice Standard or Hanafi (designer spec first, Settings Muslim page). 2 yes, hold Jumu'ah, fast-tomorrow and Eid notices during full-screen or calls as quiet Beads notices. 3 yes, Umm al-Qura Isha 120 min in Ramadan; verify the rule against a source before shipping. Also fix FEATURES_TO_ADD.md:102.
