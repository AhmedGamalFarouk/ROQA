# Muslim-user features (A to G)

Spec plus mock stills, `muslim-features/`: `01-calendar.png`, `02-friday-and-notices.png`, `03-tasbih.png`, `04-tracking.png`, `05-settings.png`, `06-themes-calendar.png`, `07-themes-notch.png`. Source `muslim-features/mock_stills.py` (Pillow stand-ins for the D2D drawing; Lamp `#FFB454`, Light `#9A5200`). Style follows `ramadan-mode.md`. No Qibla, Quran reader or AI chat. No tooltip, no UI Automation, no new timer or thread.

Build order A, B, C, D, E, F, G. Each section stands alone except as noted under "Needs".

## 0. Shared rules (all sections)
- **One schedule.** New reminders are new kinds on `prayer_tab::Event` (today `Meal`; rename or widen it to a `Kind`: None, Suhoor, Imsak, Iftar, Jumuah, Kahf, Tahajjud, Duha, Fast, Arafah, Eid, Dhikr). They come from `prayer_tab::events`, `step` and the one wait in `host/notices.rs::{refresh_prayer, fire_prayer}`. No timer, no thread. Kinds that fall after midnight use the existing neighbour-day `timeline` rule.
- **One notice row.** Notices go through the existing queue. A later one never replaces an earlier one. Only the prayer itself pauses media (`pauses_media` stays as is). New kinds are silent unless a section says otherwise.
- **Hijri through one door.** All Hijri reads go through one helper `prayer_os::hijri_adj(ymd)` = `hijri(civil(day_number + adjust))` (adjust from C). Today's header, the Today tile, the moon page, the Ramadan gate, calendar cells and every kind above use it. The `Desktop.hijri` cache key gains the adjustment, and also holds tomorrow's date (one more call per date change) for the evening-before notices.
- **Settings.** All new rows are `Kind::Combo` or toggle, same patterns as the Prayer page. Ids, fill and pick helpers live in a new `src/settings_window/muslim.rs` (like `ramadan.rs`); `settings_window.rs` (2491/2500) gets only the `mod` line and dispatch calls, `routes.rs` the card entries. Store keys are beside `premind`, `plead`, `psound` in `settings.rs`; the store holds settings and ticks only, never text.
- **Accent.** Lamp only where AGENTS.md allows: today number, progress fill, selected-chip dash, toggles' on state (existing), eyes. Ticks, marks and counters are ink. Seven themes: surface and ink change only (`06`, `07`).
- **Voice.** 7 words or fewer, no exclamation marks, no em dashes, no emoji.
- **Copy table.** In section 9.

---
## A. Hijri calendar
**Needs:** nothing (the adjustment from C joins when built; until then adjust = 0).

**Idea.** The Calendar card shows the Hijri month grid by default. The grid stays the Gregorian month of six weeks, so week rows, ISO week numbers, range pick, reminder dots, selection rows and the today marker work unchanged. Each cell gets two numbers.

**Setting.** One row on the Widgets page next to "Week numbers": `Calendar dates`, Combo(170): **Hijri first** (default), Gregorian first, Gregorian only. Key `caldate=h|g|o`. "Gregorian only" is exactly today's look, for anyone who does not want Hijri. If `hijri` returns None (no `ar-SA` calendar) the card falls back to Gregorian only silently.

**Card (`widgets` card, `host/dock_widgets.rs` Calendar arm, `graphics/card.rs::week`, `dock_menu/card.rs` row height).** See `01`, `06`.
- Header (`Item::Month`): Hijri first: bold 13 "Rajab 1448" (the Hijri month of the 15th of the shown Gregorian month, so the title does not flip half way), right caption 10.5 secondary "Dec 2026" before the arrows. Gregorian first: "December 2026" and caption "Rajab 1448". Arrows still step the Gregorian month (`pages.month` unchanged).
- Cell (two modes): primary number body 12 / 500 (0.9 ink), small number caption 10.5 at 0.42 ink below it, both inside the existing 26 px ring/band capsule, now 30 px tall; row height 32 becomes 36 in these modes only (card grows 24 px). Neighbour-month days dim as today (0.3).
- First day of a Hijri month: its small line shows the month tag instead of the Gregorian number ("Raj", "Sha", "Jum2" ...), 0.62 ink. Tags: Muh, Saf, Rab1, Rab2, Jum1, Jum2, Raj, Sha, Ram, Shw, DhQ, DhH (first letters of `prayer_tab::MONTHS`).
- Today: the primary number in Lamp (existing today marker), small number stays ink. Range band, ring, reminder dot (moved to the cell's top-right corner in two-number modes so it never touches the small number), week-number column: unchanged.
- Selected-day rows under the grid: the date row gets the Hijri date on the right: "Mon 14 Dec to Thu 17 Dec" and "5 to 8 Rajab" (secondary). Reminder list unchanged.
- Cells' Hijri: 42 `hijri_adj` calls, only when the card opens or the month changes, never per frame. Cached in the item rows already built per refresh. `Item::CalendarWeek` text stays tab-separated; each field is `primary\tsmall` joined by a unit separator or a new `Item::CalendarWeek2`; worker picks the smaller diff.
- Tests: month boundary cell shows the tag; 29 vs 30 day months; Gregorian only equals today's rows byte for byte; fallback when `hijri` is None.

**Notch.** The notch has no month grid; its Calendar widget opens this same card (`notch_clicks.rs`, `refresh_widget_popup(Button::Calendar)`), so it follows the setting. The Today page date tile (`tab_art.rs` around the `today.day`, `today.weekday`, `today.hijri` text, `graphics::Today`) follows it too: Hijri first: big Hijri day "1", line "Thu, Rajab", secondary "10 Dec 2026"; Gregorian first: big "10", "Thu, Dec", secondary "1 Rajab 1448 AH" (today's). `Today` gains no field if the swap is done where it is filled (`host/dock_widgets.rs` or its caller).

## B. Jumu'ah
**Needs:** nothing.

- **Friday wording.** On Fridays (local weekday from `day_number`) the Dhuhr entry is named "Jumu'ah" everywhere: hero name, chip, dock tile ("Jumu'ah 12:10", "Jumu'ah 42m"), card slot, heads-up and prayer notices. Always on, no setting. Same time, same sound, media pause as Dhuhr. `Prayer::name` stays; one helper `prayer_tab::label(prayer, friday)`. See `02`.
- **Reminder.** One new event kind Jumuah, `lead` minutes before Dhuhr, Friday only. If it equals the heads-up lead (`plead`), one event, not two (same dedupe as Imsak). Notice "Jumu'ah in 45 min." Silent.
- **Kahf nudge.** One event at Sunrise + 30 min, Friday only: "Friday. Surah al-Kahf today." Silent, no click action.
- **Settings.** New card "Friday" after "Ramadan": `Jumu'ah reminder` Combo(170): Off, 30, 45, 60, 90 min, default **45 min**; `Surah al-Kahf nudge` toggle, default **on**. Keys `jumuah=<min>`, `kahf=0|1`. Both ignored while Prayer reminders are off (like everything).
- Tests: Friday names; Thursday unchanged; dedupe with `plead`; the Sunrise + 30 event exists once per Friday and not on other days.

## C. More calculation methods and Hijri adjustment
**Needs:** nothing (A and D consume the adjustment).

- **Methods** (`prayer.rs::Method`, `ALL`, `key`, `label`, `from_key`, `rule`). Append, never reorder (stored by key, list order only): `karachi` "University of Karachi" Fajr 18, Isha 18; `diyanet` "Diyanet (Turkey)" Fajr 18, Isha 17; `kuwait` "Kuwait" 18 / 17.5; `qatar` "Qatar" 18, Isha 90 min after Maghrib; `tehran` "Tehran (Geophysics)" 17.7 / 14, and Maghrib at sun depression 4.5 degrees (the one rule that needs a Maghrib angle; `day` gets a small branch). The Prayer method combo (width 240) lists 9 rows (`05`). Row description gains "Pick the one your mosque follows." Tests: each method against one known city table within 1 min; stored key round trip; unknown key keeps Egyptian.
- **Hijri date row.** In "Reminders" after "Prayer method": `Hijri date` Combo(170): -2 days, -1 day, As calculated (default), +1 day, +2 days; desc "Moon sighting differs by country." Key `hijriadj=-2..2`, clamped on load. Applies everywhere through `hijri_adj` (section 0): Prayer header, Today tile, calendar, moon page, Ramadan gate, Eid and white days. The one row also serves Calendar users; no second row on the Widgets page.
- Tests: adjust moves the Ramadan gate by a day; clamp; the cache key changes with it.

## D. Sunnah and extra times
**Needs:** C's `hijri_adj` (A is not needed).

All optional; off by default except Eid and Arafah notices. New card "Sunnah" after "Friday". `05`.
| row | kind | default | what it does |
|---|---|---|---|
| Tahajjud reminder | toggle | off | Event at Maghrib + two thirds of the night to next Fajr (`timeline` has both). "Last third of the night." |
| Duha reminder | toggle | off | Event at Sunrise + 20 min. "Duha time has begun." |
| Sunnah fasting | Combo(170): Off, Mondays and Thursdays, White days, Both | Off | Event at Isha the evening before: "Tomorrow is a sunnah fast." (Mon/Thu) or "White day fast tomorrow." (13 to 15 Hijri; wins when both). |
| Eid and Arafah notices | toggle | on | Arafah: Isha the evening before 9 Dhu al-Hijjah, "Arafah is tomorrow. Fast if able."; Eid: Isha the evening before 1 Shawwal and 10 Dhu al-Hijjah, "Eid tomorrow, insha'Allah."; and at Sunrise that day, "Eid mubarak. Prayer after sunrise." |
- Skip the fasting notice when tomorrow is in Ramadan (Ramadan mode covers it), is Eid, or is 11 to 13 Dhu al-Hijjah (fasting not allowed). "Tomorrow" and the day come from the adjusted Hijri date; with the adjustment at 0 they can differ a day from local sighting, which the soft wording and the C row cover.
- Keys `tahajjud`, `duha`, `sfast=0..3`, `eid=0|1`. Silent notices. A day with a Suhoor or Imsak event keeps both (queue handles it).
- Tests: Tahajjud time for a known day; evening-before date logic at month ends (29 or 30 day month); forbidden days skipped; Mon/Thu plus white day gives one notice; Eid evening and morning once.

## E. Dhikr counter
**Needs:** nothing. The nudge needs the Prayer tab or tile like the rest.

- **Surface: a new optional notch tab "Dhikr", off by default**, the same way `Tab::Limits` exists. It shows in Settings > Tabs automatically (no new row); `Flags` and rail icon (a bead ring, 20 px grid, stroke 1.75) get one entry. See `03`. Cost: `tabs.rs` Flags to 8, `layout.rs` page art, `tab_art.rs` page, click in `notch_clicks.rs`. If the owner prefers no tab, the fallback is the Hijri-date cue on the Prayer tab swapping to this page; not chosen (hidden).
- **Page (360 x 128).** Left: count 34 / 600 (display), under it "of 33" caption secondary (or "no limit"). Right: one bead capsule 208 x 52 (radius 26) raised 0.08, pressed 0.18; phrase name 13 / 600 in it, helper "Tap to count" (0 count) or "Done. Tap to go on." (target reached) secondary, a 3 px progress track inside its foot with a Lamp fill. Whole capsule is the hit area, one tap is +1. Top right a "Reset" capsule 54 x 18 appears once count is above 0. Bottom: four phrase chips (y 92, same chip grammar and Lamp dash under the selected): SubhanAllah 33, Alhamdulillah 33, Allahu akbar 34, Free (any). Latin letters only. Tap a chip: that phrase, count back to 0.
- **State.** `dhikr=<phrase 0..3>:<count>` in the store, a number only; written through the existing coalesced pending store write, never per tap on disk. No history, no stats, no streaks.
- **Motion.** Press: bead fill 0.08 to 0.18 and back on pop (360 ms); count change on settle 260 ms; at target the track fills and the helper text cross-fades on settle. No haptics, no particles, no extra clock (frames only while a curve runs).
- **Nudge.** `Dhikr after prayer` toggle (card "Daily practice", default off): one event kind Dhikr, 5 min after each of the five prayers: "Time for a little dhikr." Silent. If the Dhikr tab is on, a click on the notice opens it; otherwise the notice is plain. Key `dhikrnudge=0|1`.
- Tests: count and phrase round trip; target text at the boundary; reset; the nudge exists five times a day, never for Sunrise.

## F. Per-prayer adhan and takbir
**Needs:** nothing (Iftar sound from Ramadan mode stays and wins at Maghrib in Ramadan).

- **One new row, no new pickers.** Top of the "Sound" card: `Sound for` Combo(170): All prayers (default), Fajr, Dhuhr (named Jumu'ah on Friday is not a separate choice), Asr, Maghrib, Isha. The existing `Prayer sound` combo, Browse and Test act on the picked prayer. For "All prayers" it is today's behaviour. For one prayer, row 0 of its list is "Same as all prayers" (the `isound_row` pattern from `settings_window/ramadan.rs`), then Silent, then files. Test plays what the picked prayer would play. See `05`.
- **Store.** Five keys `psound1..psound5` (empty means same as all), values like `psound`. Resolution at fire time: Iftar sound (Ramadan) over per-prayer over `psound`. Heads-ups keep using `psound` as today.
- **Takbir.** No separate mode. A short takbir is an audio file in the assets folders: ROQA lists any file there, and a file named `takbeer-short.*` shows as "Takbeer (short)" via `prayer_tab::label`. The owner or release adds the file; nothing else changes. (`default_sound` keeps taking the first `takbeer` file.) Missing file shows "(file missing)" as today.
- Tests: resolution order; list rows for the pick; unknown path cleared like `psound`.

## G. Prayer tracking
**Needs:** nothing. Best after B so the Friday name is right.

- **Setting.** `Prayer tracking` toggle in "Daily practice", default **off**. Off means no marks, no card note, no store line. Key `ptrack=0|1`.
- **Marks** on the Prayer tab chips (`04`): ink only, 7 px, left of the time on the chip's second line so the name is never covered. Open (its window is now): hollow ring; done: check; late: check with a dot; missed: short dash 0.42; not yet: nothing. Tap a chip with a window now or past: mark it. The mark class is automatic: a tap inside its own window (prayer time to the next prayer, Isha to Fajr) is done, after the window is late; tapping a marked chip clears it. Past and unmarked chips show the dash (missed is derived, never stored). Future chips ignore taps.
- **Dock card.** One secondary note under the slots, "This week 28 of 35" (done plus late over five a day for 7 days). No button; marking happens on the notch.
- **Store.** `ptrack` line stays tiny: last 7 days as hex, three digits per day (5 prayers x 2 bits: 1 done, 2 late), e.g. `pdays=20797:2a1,3ff,...` (first number is the newest day's `day_number`); shifted on a new day. Ticks only, never text.
- **Tap path.** Joins the notch click path (`host/notch_clicks.rs`) like the Ramadan tick chip; hover and press use the chip's existing raised/hover fills. Motion: the mark swaps on pop 360 ms.
- Tests: window class boundaries (59 s before and after the next prayer), Isha across midnight, 7 day shift, clear on second tap, tally.

---
## 9. Copy (voice rules hold)
| where | line |
|---|---|
| Jumu'ah reminder | Jumu'ah in 45 min. |
| Jumu'ah time | Jumu'ah now. |
| Kahf nudge | Friday. Surah al-Kahf today. |
| Tahajjud | Last third of the night. |
| Duha | Duha time has begun. |
| Sunnah fast | Tomorrow is a sunnah fast. / White day fast tomorrow. |
| Arafah | Arafah is tomorrow. Fast if able. |
| Eid evening / morning | Eid tomorrow, insha'Allah. / Eid mubarak. Prayer after sunrise. |
| Dhikr nudge | Time for a little dhikr. |
| Tasbih | Tap to count / Done. Tap to go on. / of 33 / no limit / Reset |
| Card note | This week 28 of 35 |
| Settings (new rows) | Calendar dates; Hijri date: Moon sighting differs by country.; Jumu'ah reminder: Before the prayer, on Fridays.; Surah al-Kahf nudge: A quiet line on Friday morning.; Tahajjud reminder: At the start of the last third of the night.; Duha reminder: Shortly after sunrise.; Sunnah fasting: The evening before.; Eid and Arafah notices: Follows the Hijri date above.; Dhikr after prayer: A short nudge, 5 min after each prayer.; Prayer tracking: Tap a prayer to mark it. Kept on this PC.; Sound for: Pick a prayer, then its sound. |

## 10. New Settings rows (11)
Calendar dates (Widgets page); Hijri date; Jumu'ah reminder; Kahf nudge; Tahajjud; Duha; Sunnah fasting; Eid and Arafah; Dhikr after prayer; Prayer tracking; Sound for. New cards: Friday (2), Sunnah (4), Daily practice (2). Methods add list rows only.

## 11. Code reuse map
`prayer_tab.rs` (`hijri_text`, `hijri_fields`, `MONTHS`, `Event`, `events`, `step`, `notice`, `view`, `label`, `moon_day`); `prayer_os::hijri`; `prayer.rs` (`Method`, `timeline`, `Prayer`); `widgets.rs::{month_grid, iso_week, civil}`; `host/dock_widgets.rs` Calendar arm; `graphics/card.rs::week`; `dock_menu/card.rs` row heights; `host/notices.rs::{refresh_prayer, fire_prayer}`; `host/weather_feed.rs::prayer_card`; `graphics/tab_art.rs::prayer_page` and Today tile; `host/notch_clicks.rs`; `tabs.rs`; `settings.rs`; `settings_window/{routes,ramadan}.rs`. Line ceilings: `tab_art.rs` (1809) and `settings_window.rs` (2491/2500) are the tight ones; put new page art and Settings code in new files.

## 12. Edge cases
- No place: no times, so no Friday, Sunnah, nudge or tracking surfaces (message page as today). The calendar still works (it does not need a place).
- Polar day or night: Tahajjud and Duha skip when Sunrise or Fajr is missing.
- Hijri unavailable: calendar falls back to Gregorian only; Hijri-based kinds are not created.
- Midnight: Hijri day, tracking day and the weekday change together at local midnight (Umm al-Qura convention already used).
- DST night: inherits the existing neighbour-day `shortcut`.

## 13. Decisions made (no owner questions)
1. Hijri first is the default, as asked; "Gregorian only" is kept as a third choice so nobody is forced into Hijri.
2. The small Gregorian number sits below the Hijri one, not beside it (a 36 px cell has no room for two numbers side by side); row height grows 32 to 36 in the two-number modes only.
3. Calendar navigation stays Gregorian-month based; the title uses the Hijri month of the 15th. Smallest change.
4. The notch has no month grid; the Today tile and the Calendar card opened from it follow the one setting.
5. Jumu'ah wording is always on, no setting; the reminder defaults to 45 min on, Kahf nudge on, because prayer reminders are themselves opt-in. Sunnah items are off except Eid and Arafah, as asked.
6. Kahf nudge at sunrise plus 30 min (a reasonable morning moment without a new time source).
7. Evening-before notices at Isha so intention can be made before Fajr.
8. Fasting notices skip Ramadan, Eid and 11 to 13 Dhu al-Hijjah.
9. Dhikr is an optional notch tab (precedent: Limits), not a crowded Prayer tab. Count and phrase persist as numbers only; no history.
10. Nudge after prayer is 5 min, fixed, silent, no setting for the delay.
11. Per-prayer adhan is one "Sound for" selector over the existing sound rows, not five rows; the short takbir is an audio file in the assets folder, no new feature.
12. Tracking marks are classified by the time of the tap (done in the window, late after, missed derived); one tap, no menu. Stored: 7 days of 2-bit ticks.
13. The one Hijri adjustment row is on the Prayer page only; it affects the Calendar too.
14. Tehran needs one small Maghrib-angle branch in `prayer.rs`; the other four methods are table entries.

## 14. Worker notes
Each section: its tests above, `verify.ps1`, exe byte delta in the report, live check on the second monitor (card, notch, notices, one light and one glass theme). A, B, C touch shared Hijri and name code: build in order. D's notices all need C. Mocks are stand-ins; match the existing D2D grammar, not pixel positions.
