# 12. Weather and calendar | Answer a time-bound question

## 1. Verdict

The audit's top item, the shared calendar glyph, is real but small. The bigger problem is that **the notch Weather page can be wrong**. Its strip lists the fetched hours without dropping ones already past, and its big temperature stays "current" for days with only a small "updated 2 d ago" footer. The dock card already handles both cases correctly.
Most important change: **make the page read the same way the card does.** List only the hours still ahead. Once the report is too old, stop showing it as the weather now. Then give the days switch its own glyph.

## 2. Audit claims checked

Static read of HEAD `e779553` plus the uncommitted edits in the shared checkout. Nothing was built or run.

| Claim | Finding | Evidence |
|---|---|---|
| Weather has hourly data and a multi-day forecast behind a calendar glyph | VERIFIED. The header disc swaps the 4-hour tile for the next 4 days and draws `Glyph::Calendar`. Data: `forecast_hours=6` (4 kept), `forecast_days=5` (4 kept, tomorrow on). | `src/graphics/tab_art.rs:1042-1062`, `src/weather.rs:434-442`, `:14-16` |
| The dock also has a real calendar; one symbol, two destinations | VERIFIED. The dock Calendar tile uses the same `Glyph::Calendar`. | `src/graphics/card.rs:533` |
| Put city and freshness near the forecast | PARTLY VERIFIED. The page title shows the geocoded city. With Detect location it shows the literal "Current location", because Open-Meteo has no reverse lookup. Freshness appears only in the footer, and only after an hour ("Open-Meteo · updated 3 h ago"). | `src/weather.rs:914`, `:422-425`, `:867-873`, `:906-912` |
| Never present old conditions as current | WRONG today (the gap is real). The page has no age limit: the hero temperature, condition and H/L from a report days old draw as now. The dock tile shows `--` after 6 h (`TILE_STALE`), but the page ignores that rule. The card's "Rain soon. Take an umbrella." / "Hot out" line also reads the current code of a stale report; only its "Rain in N min" part is held to fresh data. | `src/weather.rs:26`, `:756-758`, `src/host/weather_feed.rs:186-200`, `src/host/dock_widgets.rs:1030-1041` |
| (Not in audit) The page strip shows past hours | Finding. `view` maps `report.hours` as stored (the hours after the fetch hour), but the card uses `ahead()`. Background reads are up to 3 h apart, and failed reads back off for 15 to 60 min. During those gaps the page can show "2 PM 3 PM 4 PM 5 PM" at 4:30 pm. README says this about the card only. | `src/weather.rs:919-926` vs `:951-984`, `:695-713`, `README.md:44` |
| Decision line "Rain likely after 4 pm", only if the data supports it | PARTLY VERIFIED premise. ROQA already has a next-hour line ("Rain in 40 min" pill and card), based on weather codes only. There is no probability field (`precipitation_probability` is not requested), so "likely" is not supported today. A "Rain from 4 pm" line over the hours ahead is supported. | `src/weather.rs:118-162`, `src/host/notices.rs:432-447` |
| Keep selected dates consistent across views | UNVERIFIED as a problem. Weather days and the Calendar selection are separate surfaces and share no state. Nothing contradicts. The data to show a forecast on a picked Calendar day (tomorrow to +4) already exists and is unused there. | `src/host/dock_widgets.rs:905-967` |
| Moon detail secondary unless sought | VERIFIED already. The moon has its own optional dock button and popup (Settings > Prayer). It is not on the Weather page. | `src/dock.rs:299-300`, `cook/design/moon-and-screenshot-pill.md` |
| Separate a temporary lookup from the prayer location; explain shared scope | Premise WRONG, half done. ROQA has no temporary lookup: there is one place, set by city or Detect, and Prayer reuses it. The scope is already explained in Settings ("Worked out here from your Weather location."). | `src/weather.rs:614-618`, `src/settings_window/routes.rs:593` |
| (Check) Location independence | VERIFIED. Weather can be off while Prayer still gets its place: one lookup, never a forecast refresh. A failed forecast for a new place never shows the old city's report. | `src/weather.rs:616`, `:789-823` |

Performance today fits priority 1. There is one HTTP job at a time on the weather worker, the host decides when to fetch with no polling, the page text is rebuilt only on data or minute change while it shows, and failures back off for 15 then 60 min.

## 3. Market notes

- **Itsycal** (macOS menu-bar calendar): month grid, day in the menu bar, events and ISO week numbers in the popover, and no weather at all ([SourceForge](https://sourceforge.net/app/itsycal/mac/), [version history](https://mowglii.com/itsycal/versionhistory.html)). Lesson: a glance calendar earns its place by showing what is on a day. ROQA's Calendar already lists reminders for a picked day. A forecast for that day is the one fact ROQA has and Itsycal lacks.
- **Boring Notch** (macOS notch): calendar plus shelf, and weather still sits on the roadmap ([GitHub](https://github.com/TheBoredTeam/boring.notch)). Notch-weather apps like NotchThings and NotchNest exist on the App Store ([NotchThings](https://apps.apple.com/us/app/notchthings/id6762610441)). Lesson: weather in a notch is not yet a solved, copied pattern, so ROQA can lead on honesty rather than features.
- **Cloudmesh / WeatherAI** release notes: stale cached weather "pretending it was fresh" was a bug they fixed. Each now shows the age, and offline mode says it is offline ([Cloudmesh](https://apps.apple.com/app/id6760612651), [WeatherAI](https://apps.apple.com/app/id6740167974)). Lesson: showing staleness is how weather apps earn trust. ROQA's page fails that test today.
- **Windows 11 taskbar weather**: users report a temperature that "would remain the same the entire day" with no hint it is stale ([Tech Community](https://techcommunity.microsoft.com/t5/windows-insider-program/weather-taskbar-widget-not-updating/m-p/3249083)). Lesson: what ROQA replaces fails silently. A visible age is a real edge.
- **Open-Meteo** offers `precipitation_probability` hourly and `precipitation_probability_max` daily in the same request ([docs](https://open-meteo.com/en/docs)). If the owner wants "likely", adding it costs one query parameter.

Where ROQA can be different: it is honest about time. The page and card never show old weather as now, and the Calendar answers "what about Friday?" with the forecast already in hand.

## 4. Ranked proposals

None adds a thread, a timer or a fetch. Sizes are release-exe guesses.

**1. The page shows only hours still ahead. H / S / non-UI / ~+100 B.**
- `weather::view` takes `offset_min` and maps `ahead(report, wall, offset_min)` instead of `report.hours`, the same call `band` makes. The page then matches the card and README.
- Keep 6 stored hours instead of 4 (`HOURS = 6`; the request already returns 6), so 4 remain ahead for the first 2 hours after a fetch. `Report::to_line` writes any count and `from_line` caps at `HOURS` (`src/weather.rs:553`), so both follow the constant; old 4-hour lines still read.
- Touches: `src/weather.rs` (`view`, `HOURS`, a test for "4:30 pm drops the 2 and 3 pm cells"), `src/host/weather_feed.rs:73` (pass `local.offset_min`). Perf: same per-minute rebuild, which already runs while the page shows.

**2. Old weather never reads as now. H / S / UI (copy and ink) / ~+400 B.**
- Use one age rule everywhere: `TILE_STALE` (6 h), which the dock tile already uses. Past it, the page hero keeps the last reading but the condition line reads "From 9 h ago" (or "From yesterday"). The temperature draws at secondary ink, the hours strip hides (they are past), and the days stay (dated). Under 6 h, today's footer age stays as is.
- On the card, the rain/heat/cold line follows the same rule (`fresh` today covers only "Rain in N min"). Past 6 h, no advice line.
- Offline: when the last read failed with `Network`, the footer says "Offline · updated 9 h ago" instead of "failed, 4 min ago" (the designer confirms the copy).
- Touches: `src/weather.rs` (`view` gets a `stale` flag/copy), `src/graphics/tab_art.rs::weather_page` (ink and strip hide), `src/host/weather_feed.rs::weather_card`. Perf: none.

**3. The days switch gets its own glyph. M / S / UI / ~+300 B.**
- This is the audit's item 1. A text label "Next 4 days" does not fit the 24 DIP header disc, and tooltips are banned. Instead, draw a new outline glyph (for example four short columns rising from a baseline, which reads as "days ahead") so the calendar glyph means only the Calendar. The disc's place, hover, accent-when-active and motion stay unchanged (`cook/design/weather-days.md`).
- Touches: `src/graphics/glyphs.rs` (one glyph, raster test), `src/graphics/tab_art.rs:1061`.

**4. "Rain from 4 pm" on the page. M / S / UI (copy) / ~+600 B.**
- When it is dry now and one of the hours ahead (up to 4) is wet, the condition line reads "Rain from 4 pm" (the hour comes from `hour_label`). It reuses `rain_soon`'s wet test over `ahead()`. It shows only while fresh (P2) and never says "likely" (codes only).
- The existing one-hour pill and card line stay. This only extends what the page says, from the same data.
- Touches: `src/weather.rs` (a `rain_from` beside `rain_soon`, tests), `view`. Perf: none.

**5. A picked Calendar day shows its forecast. M / S / UI / ~+800 B.**
- If the day is tomorrow to +4 and a fresh report holds it, one row under the day head reads "Rain · 24° / 15°", using the same icon and words as the days tile. This needs no new state: `Feed.report.days` is already in the host.
- Touches: `src/host/dock_widgets.rs::day_rows` (one more input), the calendar popup's row kinds in `src/graphics.rs`. Perf: none, since it is built when the popup builds.

**6. A name for a detected place. L / M / UI / size unknown.**
- "Current location" is honest but vague. Reverse lookup needs a new service: Open-Meteo has none, and Windows `MapLocationFinder` needs a Bing Maps key and is deprecated. Options: let the typed city's name label a detected place nearby, or leave it as is. Recommend leaving it as is and logging it in `FEATURES_TO_ADD.md`.

**Cut: the audit's "temporary lookup of another city".** It is a new feature (a second place, a second feed slot, a search UI) for a use the owner never asked for. The scope note it wanted already exists (`routes.rs:593`). Recommend no build. See Owner decisions.

## 5. First slice

P1 plus the non-UI half of P2 (the card's advice line follows the 6 h rule). No visuals change, so there is no design gate.

Done when:
- `weather::view` lists only hours with `at > wall` (legacy rows read by position, as `band` does), and stores up to 6.
- A unit test proves that a report fetched at 13:15 and viewed at 16:30 shows hours from 17:00 on, never 14 to 16.
- A unit test proves that a card for a report 7 h old has no "Take an umbrella"/"Hot out"/"Cold out" line, and that one 30 min old still has it.
- `scripts\verify.ps1` passes; the exe byte delta is reported (expected under +200 B).
- README line 44 ("The card lists only the forecast hours still ahead") is changed to say the page does too.

## 6. Design handoff

The Opus designer extends `cook/design/weather-days.md` (no new spec file) with:
- **P2 stale hero:** copy for the old-data line (7 words or fewer, for example "From 9 h ago", "From yesterday"). Hero ink past 6 h. What the hours tile shows when every hour has passed (hidden, or one line such as "Hours return on next update"). Offline footer copy. Stills: Classic and Light, fresh vs 9 h old vs offline.
- **P3 glyph:** the "days ahead" outline glyph on the 20 grid (stroke 1.75, round caps), its 24-unit path, and a side-by-side with `Calendar` and `Clock` at 16 and 20 px proving the shapes are told apart. Stills: header rest/hover/active.
- **P4 line:** where "Rain from 4 pm" sits (it replaces the condition word, or shares its line with H/L) and how it truncates against `H 29° L 18°`.

The designer adds to `cook/design/calendar-extras.md`:
- **P5 forecast row:** the row kind (reuse `Item::Pair` or a small icon row), copy, and order relative to reminders and Remind me. Stills: tomorrow picked with and without reminders, and a day +6 with no forecast.

## 7. Owner decisions

1. **Should the notch Weather page stop showing old weather as if it were now?** Past 6 hours (the dock tile's rule), it would say "From 9 h ago" and dim. Recommend yes.
2. **The days button uses the same picture as the dock Calendar. Should it get its own?** Recommend yes: a "days ahead" icon, and the calendar icon then means only the calendar.
3. **Should the Calendar show the forecast when you pick one of the next 4 days?** It uses data ROQA already has. Recommend yes, after 1 and 2.
4. **Do you want to look up another city's weather without changing your prayer location?** It is a new feature with a second place and a search box. Recommend no; Settings already says Prayer uses the Weather location.
5. **Should ROQA say how likely rain is ("60% rain at 4 pm")?** It adds one field to the same Open-Meteo request, plus slightly more text. Recommend not now: "Rain from 4 pm" from the data already fetched is enough.

## 8. Decision log (auto-decided, owner asleep)

- CEO review mode: SELECTIVE EXPANSION (hold scope, accept only proposals that reuse data in hand). Recommended option taken.
- Audit item 1 (label "Next 4 days"): reframed as a glyph, because a text label does not fit the 24 DIP disc and tooltips are banned (AGENTS.md). Nothing is reopened.
- Audit item 2 "likely": downgraded to "Rain from" because no probability data is fetched. Adding it is left as an owner question.
- Audit item 3 (temporary lookup): recommend cutting. It is an unasked feature, and the scope note already exists.
- Stale threshold: reuse `TILE_STALE` (6 h) rather than invent a new one (one rule across the tile, card and page).
- `HOURS` 4 → 6: the API already returns 6, so the change only keeps the strip full after an hour. The store line format already takes any count.
- Detected place naming: deferred (L impact, needs a new service). Log it in FEATURES_TO_ADD.md (left for the Chief; this phase writes one file only).
- Eng review: every proposal stays on the UI thread's existing per-minute rebuild or popup build, with no new worker, timer or fetch. Rust notes: pass `offset_min` by value, keep `view` pure (`Instant`/wall in, strings out) so the new tests need no Windows calls.
- Design review: P2 to P5 change visuals, so the AGENTS.md design-first rule applies. Specs extend the two existing design docs instead of new files.
- Spacing not re-planned (`cook/design/spacing-system.md` untouched by these proposals; P2/P4 reuse existing rows).

## Owner answers (owner asleep, Chief auto-accepted 2026-12-14)
Dim stale weather yes; new glyph for the days switch yes; forecast on a picked Calendar day yes, later; separate city lookup no (cut); rain probability not now. Build P1 now (non-UI: hours ahead only in the notch, no advice line on reports older than 6 h); P2 to P5 designer first.
