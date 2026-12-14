# Weather and calendar: stale weather, days glyph, a picked day's forecast

Design handoff, 2026-12-14. Ready for implementation. Source: `reports/modules/12-weather-calendar.md` (owner answers accepted: P2 dim stale weather, P3 own glyph for the days switch, and the forecast on a picked Calendar day, report P5). Out of scope: rain probability, the city lookup (cut) and "Rain from 4 pm" (report P4, not in this brief).
Checked against: `src/graphics/tab_art.rs::weather_page` and `days_disc`, `src/weather.rs::view`, `TILE_STALE`, `age_text`, `Fail`, `src/graphics.rs` dock weather glyph, `src/host/dock_widgets.rs::day_rows`. Base doc: `cook/design/weather-days.md`. Spacing is unchanged (`cook/design/spacing-system.md`): every part below reuses an existing slot or row.

## 1. Stale weather (P2)

There is one age rule: `TILE_STALE` (6 h), the one the dock tile already uses. Under 6 h, nothing changes.

**Notch Weather page, report 6 h old or more** (`stale.png`):

| part | fresh (today) | stale |
|---|---|---|
| hero glyph (16, 40, 36) | last condition, icon ink 1.0 | same glyph, ink 0.62 (secondary) |
| hero temp (60, 36) | 34/700, ink 1.0 | same text, ink 0.62 |
| condition line (16, 84) | `Partly cloudy`, 12/400, ink 0.85 | `From 9 h ago`, same font and ink |
| H / L (right aligned, ends at 164) | `H 29°  L 18°` | hidden (it was the range for that day, not today) |
| hours tile | next 4 hours | tile stays, one line: `Hours return on next update` (10.5/400, ink 0.62, centred, the same style as `Days arrive on next update`) |
| days switch and days tile | as built | unchanged: days are dated, the view already drops past days |
| footer | `Open-Meteo · updated 3 h ago` | unchanged rule: `Open-Meteo · updated 9 h ago` |

- Age copy reuses `age_text`: `From 9 h ago` up to 47 h, then `From 2 d ago`. No "yesterday" (that needs calendar math and can be wrong across midnight).
- The empty hours line shows whenever `view.hours` is empty, stale or not (with P1's six stored hours that is about when the report turns 6 h old).
- No accent anywhere in this state. No new motion: the ink changes on the per-minute rebuild that already runs.

**Offline footer.** When the last read failed with `Fail::Network` and a report is kept: `Open-Meteo · offline, updated 9 h ago` (under 1 h old: `Open-Meteo · offline`). `Fail::Data` keeps today's `failed, 23 min ago`. The report's age is what matters, so the footer shows it, not the time of the failure.

**Dock tile.** Past 6 h it already shows `Glyph::Cloud` and `--` (`graphics.rs`, `dock_widgets.rs:256`). Change only the ink: glyph and text at 0.62 of the dock's usual glyph and text ink, so the tile reads as "no reading" instead of "cloudy, unknown". The same dim applies when there is no report at all (same `None` path). The card keeps its age line as today.

## 2. Days switch glyph (P3)

New `Glyph::Ahead`: a sun with rays on its leading side only, and a chevron pointing to later days. It is drawn in the existing disc; the disc's place (`layout::days_button`), hit box, fills, accent-when-active and the 240 ms SLIDE tween stay as built. `days_disc` swaps `Glyph::Calendar` for `Glyph::Ahead`; `Glyph::Calendar` then means only the dock Calendar.

24-unit path (the unit `glyphs.rs` uses; stroke 1.75 on the 20 grid, round caps and joins, no fill):

```
M5 12a3.5 3.5 0 1 0 7 0a3.5 3.5 0 1 0 -7 0z
M8.5 3.5v1.5M8.5 19v1.5M1.5 12h1.5M4.26 7.76l-1.06 -1.06M4.26 16.24l-1.06 1.06
M16 7l5 5l-5 5
```

- Sun centre (8.5, 12), r 3.5; rays from r 6 to 7.5 at top, bottom, left and the two left diagonals; chevron 16..21. Gap from sun to chevron 4 units (1.3 px clear at 16 px).
- Told apart (`glyph.png`, 16 and 20 px): Calendar is a box with a rule and ticks; Clock is a ring with hands; Clear is a sun with eight rays and no chevron. The chevron is the shape no other glyph in the header or hero has.
- States: rest ink 0.85; hover the existing hover fill; active the selected fill and the accent stroke (Lamp, Light `#9A5200`). Unchanged from `weather-days.md`.
- `ALL` grows by one; the glyph raster test covers it.

## 3. Forecast on a picked Calendar day (report P5)

One read-only row in the Calendar card, reusing `Item::Pair` (no new row kind) (`calendar-day.png`):

- **Text:** `{condition}\tH 24°  L 15°`. The condition is `Icon::label()` (the words the page hero uses); H/L uses the page's range format and the user's unit.
- **Order:** day head, forecast row, the day's reminders (or `No reminders yet`), `Reminders are full` if shown, then the action row (`Remind me`, date switch). The forecast comes first because it is about the whole day.
- **Shown when:** one day is picked (not a range), it is tomorrow to +4, Weather is on, and `report.days` holds that day: the same days the page's days tile shows. Today shows no row (the page hero has today). Past days, +5 and later, ranges, no report: no row, no placeholder text.
- **Age:** daily forecasts are dated, so the 6 h rule does not hide them. This matches the page, which keeps the days tile when stale.
- No glyph, no accent, no new copy beyond the condition words that already exist. Built with the popup (no new state, `Feed.report.days` is already in the host).

## Copy

| where | text | words |
|---|---|---|
| page condition line, stale | `From 9 h ago` / `From 2 d ago` | 4 |
| hours tile, no hours ahead | `Hours return on next update` | 5 |
| page footer, offline | `Open-Meteo · offline, updated 9 h ago` | 6 |
| Calendar forecast row | `Light rain` + `H 24°  L 15°` | existing words |

No exclamation marks, no em dashes, sentence case. In-tile and footer lines have no end mark, like the existing ones.

## Tests to add

1. `view` at 7 h: `stale` set, condition `From 7 h ago`, range empty, hours empty; at 5 h unchanged; at 50 h `From 2 d ago`.
2. Footer: `Network` fail with a 9 h report reads `Open-Meteo · offline, updated 9 h ago`; `Data` fail unchanged.
3. `day_rows`: tomorrow with a report day gives Head, Pair (forecast), then reminders; +6 and a range give no forecast row; Weather off gives none.
4. Glyph: `Glyph::Ahead` in `ALL`, passes the raster/stroke tests.

## Implement checklist

Read `.agents/skills/rust-best-practices/SKILL.md` first. Smallest complete change; no new setting, timer, thread, fetch or row kind.

1. `src/weather.rs`: `View` gets `stale: bool`; `view` sets it from `!feed.tile_reads(wall)`, swaps `cond` for the age line, empties `range`; footer offline wording. Tests 1, 2.
2. `src/graphics/tab_art.rs::weather_page`: hero glyph and temp ink 0.62 when `stale`; the empty-hours line; `days_disc` draws `Glyph::Ahead`. Keep the file under its line ceiling.
3. `src/graphics/glyphs.rs`: `Glyph::Ahead` path, `ALL`. Test 4.
4. `src/graphics.rs`: dock weather glyph and text at 0.62 when `read.weather` is `None`.
5. `src/host/dock_widgets.rs::day_rows`: one more input (the picked day's forecast, or `None`), the Pair row after the head. Test 3.
6. README weather lines and `graft/src/*.md` cards if they become wrong. `scripts\verify.ps1`; report the byte delta. Live check on the second monitor, Classic and Light, °C and °F: a 9 h old cached report, offline, and tomorrow picked in the Calendar.

## Stills

Static mocks, not app shots; weather glyphs are stand-ins, `Glyph::Ahead`, Calendar and Clock are drawn from their real paths. Source: `weather-calendar/mock_stills.py` (Pillow, mock only).

- [Stale page and dock tile](weather-calendar/stale.png): Classic and Light, fresh vs 9 h old vs offline.
- [Days switch glyph](weather-calendar/glyph.png): beside Calendar, Clock and Clear at 16 and 20 px; header rest, hover, active.
- [Calendar forecast row](weather-calendar/calendar-day.png): tomorrow with and without reminders, a day 6 ahead with none.

## Design review

Accent: only the active days switch (selected indicator), as before. Stale state uses ink tiers only (0.62 secondary), never colour. Shape grammar: no new shape; the empty-hours line sits in the existing r 14 tile. Icon: one outline glyph on the 20 grid, round caps. Motion: none new. Voice: 3 new lines, each 6 words or fewer.
