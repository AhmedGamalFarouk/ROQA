# Weather days

Design handoff, 2026-12-01. Mode: Operate. Ready for implementation. Authority: AGENTS.md, cook/brand/BRAND.md, checked against the current Weather page (`src/graphics/tab_art.rs::weather_page`, the shared header in `tab_art.rs::page`), the page grid (`src/layout.rs`: `PAD`, `HEAD_Y`, `PAGE_TUNE`, `ACTION`, `gear`), the notch clicks (`src/host/notch_clicks.rs`), the data (`src/weather.rs`: `forecast_path`, `parse_forecast`, `Report`, `view`) and `src/motion.rs`. No production code changed.

## What it does

The Weather page shows today (big temperature, condition, H/L) and a tile with the next 4 hours. A calendar button in the header swaps that tile to the next 4 days (weekday, icon, high, low). Pressing it again swaps back. Nothing else on the page moves.

## Placement and why

**A 24 DIP disc in the header's action slot, immediately left of the tune disc: x 288, y 7, 24 x 24 (body DIPs). Glyph 16 x 16 at x 292, y 11.**

- The page grid already reserves "one context action just before" the tune disc (`layout.rs` grid comment, `ACTION` ends at x 312). The disc ends at 312, an 8 gutter before the tune disc (320). It clears the mascot's eyes (171 to 189) and the title (16 to 166).
- Same size, y and hit rule as the tune disc, so the header reads as one row of two discs.
- **Only the strip tile changes, the hero stays.** The tile keeps its exact rect (x 176, y 36, 168 x 60, r 14) and pitch 42, so the page height, notice footer, compact notch and media panel behave exactly as today. Today's high/low is already in the hero, so the days start at tomorrow.
- Rejected: a Files | Copied style text switch in the title slot (the title holds the city name); a swipe or scroll on the tile (not discoverable, the notch has no scroll pages); a full width 7 day strip (drops the hero, needs a new page layout and a second height; 4 days fit the existing tile with zero layout risk). If the owner wants 7 days, that is a separate redesign of the page, not this change.

## Look

| part | rest (hours) | hover (hours) | active (days) |
|---|---|---|---|
| disc fill | none | ink 0.08 | ink 0.10 (the selected fill, same as Shelf's switch) |
| glyph stroke | ink 0.80 | ink 0.80 | accent (Lamp; Light `#9A5200`) |

- New glyph `Glyph::Calendar`, one outline style (20 grid, stroke 1.75, round caps and joins, no fill): a rounded rect 2.5..17.5 x 4..17.5, r 3; a rule at y 8.5 across it; two binding ticks at x 6.5 and 13.5 from y 2 to 5.5. In the 24 path units `glyphs.rs` uses (scale 1.2): `M5 4.8h14a3 3 0 0 1 3 3v10.2a3 3 0 0 1-3 3h-14a3 3 0 0 1-3-3v-10.2a3 3 0 0 1 3-3zM2 10.2h20M7.8 2.4v4.2M16.2 2.4v4.2` (implementer: keep the glyph's optical weight equal to `Clock` in the glyph raster test).
- Accent only while days show (the selected indicator rule). Hover uses the tune disc's hover exactly; if the tune disc has no hover fill, neither does this one.
- No tooltip, no label next to it. Hidden (and not hit-testable) whenever the page shows a message instead of data (`view.message.is_some()`): there is no tile to switch.

## The days tile

Same tile, four 42 DIP cells, left to right Tomorrow +0..+3 (e.g. Wed Thu Fri Sat). Cell rows in body DIPs (tile top 36):

| row | y, h | font | ink |
|---|---|---|---|
| weekday | 41, 11 | 10 / 400, centred | 0.6 |
| icon | 53, 14 x 14 centred | `Glyph::weather(Icon::from_wmo(code))` | 0.85 |
| high | 68, 12 | 12 / 600 (SEMI), centred, tabular | 1.0 |
| low | 81, 11 | 10.5 / 400, centred, tabular | 0.6 |

Bottom margin to the tile edge 4. Hours cells stay as today (label 42, icon 56, temp 73). Worst case `-12°` / `-20°` and `100°` (F) fit 42 with room (measured in the mock).

- Weekday names: English `Sun`..`Sat`, the same set `prayer_tab.rs` and `dock_widgets.rs` already use (ROQA's copy is English). Derived from the daily `time` date via `prayer_tab::day_number(ymd)`; 1970-01-01 is a Thursday.
- Fewer than 4 days in the data: draw the ones there are from the left, like the hours strip does.
- Units: the same `degrees(tenths, fahrenheit)` as the hours.

## Copy

| where | text | words |
|---|---|---|
| days tile, report has no days (cached from before this change) | `Days arrive on next update` | 5 |
| weekday labels | `Sun` `Mon` `Tue` `Wed` `Thu` `Fri` `Sat` | 1 |

No other new text. Footer (`Weather by Open-Meteo.com · 2 h ago`), hero and empty states are unchanged. The no-days line: 11 / 400, ink 0.6, centred in the tile.

## States

| state | when | button | tile |
|---|---|---|---|
| no data | `view.message` set (loading, no city, failed) | hidden | the existing message, unchanged |
| hours | default, or after pressing in days | rest | next 4 hours (today's behaviour) |
| days | pressed in hours | active | next 4 days |
| days, none yet | days chosen, `report.days` empty after filtering | active | `Days arrive on next update` |
| switching | 240 ms after a press | target state colours lerp with the tween | see Motion |

A press while switching retargets the tween from where it is (no queue, no snap).

**Remembered: in memory, for the session.** One `bool` on the host's page state (beside `pages.weather`). It survives tab switches and panel close/open; ROQA restarts in hours. No settings key: nobody asked for one, and hours is the right default (it answers "do I need an umbrella now"). Upgrade to a store key only if the owner asks.

## Motion

- One `Tween` (`days_fx`, 0 hours .. 1 days) on the notch's existing motion clock, `motion::SLIDE`, `motion::PAGE_TIME` (240 ms): the strip switch is a page-level change, so it uses the page curve.
- Out then in: the old cells fade and slide 8 DIP toward the leaving side over the first half (`a = 1 - 2t`), the new cells fade in from 8 DIP on the other side over the second half (`a = 2t - 1`). Going to days, cells move left (days come from the right); back to hours, the reverse. The tile itself never moves or fades.
- The glyph colour (ink 0.8 to accent) and disc fill (0 to 0.10) lerp with the same tween value.
- Frames only while `days_fx.running(now)`; the frame loop stops when it lands (same pattern as `page_fx`). Hidden panel: set the tween to rest at its target, no frames.
- Reduced motion ("fast"): `motion::paced` already scales time x0.6 and SLIDE has no overshoot; nothing extra.
- A tab switch during the tween: the page slide (`page_fx`) carries the whole page; `days_fx` keeps running to its target underneath.

## Layout across sizes and directions

- Plain panel 360 x 128: as specified. The tile is the same rect as today, so the notice row and its footer push exactly as they push the hours tile now.
- Compact notch and the media panel: the Weather page is a plain page; neither changes the page grid or the tile, so no new numbers. The button follows `layout::gear`'s plain-page rule (header right slot).
- Wide page (Widgets, 420): not Weather; not affected.
- DPI: all numbers are DIPs through `scaled_bounds`; glyph snapped like other header glyphs.
- RTL: the notch is not mirrored in RTL (only the dock is, `host.rs` `rtl`). The hours strip runs left to right in RTL today; days do the same, and the button stays left of the tune disc. The city title keeps the existing RTL text path. Labels are English 3 letter names, so no width surprise from long localized names.

## Themes

Surface and ink only change; the accent is the theme's accent.

| theme | body | ink | active glyph |
|---|---|---|---|
| Classic | `#000000` | `#FFFFFF` | `#FFB454` |
| Light | `#ECEEF2` | `#14161A` | `#9A5200` |
| Midnight | `#0B1020` | `#E8EEFF` | `#FFB454` |
| Frosted tint | rgba(16,20,32,.74) baked | `#FFFFFF` | `#FFB454` |
| Liquid glass | rgba(16,24,42,.76) with sheen | `#FFFFFF` | `#FFB454` |

"Match system accent" overrides the active glyph stroke like every accent stroke. High contrast follows the existing palette.

## Data change

`forecast_path` today: `&daily=temperature_2m_max,temperature_2m_min&forecast_days=1&forecast_hours=6`.

New: `&daily=weather_code,temperature_2m_max,temperature_2m_min&forecast_days=5&forecast_hours=6`.

- Extra Open-Meteo daily field: **`weather_code`** only. `forecast_days` 1 to **5** (today + 4). `forecast_hours=6` keeps the hourly list at 6 rows regardless of `forecast_days`, so hours and `rain_soon` are unchanged.
- Reply grows by about 130 bytes (4 more dates, 4 more of each temperature, 5 codes).
- **Fetch cadence unchanged**: same single request, `OPEN_STALE` 1 h and `BACKGROUND` 3 h, same `Feed` rules. No new request, timer or thread.
- Parse (`parse_forecast`): daily index 0 still gives `hi`/`lo` (unchanged fallback to now). Indices 1.. zip `time`, `temperature_2m_max`, `temperature_2m_min`, `weather_code` into days; a row with a bad date or null drops that row; take at most 4 (`const DAYS: usize = 4`).
- Struct: `pub struct Day { pub day: i32, pub hi: i16, pub lo: i16, pub code: u8 }` (Unix day number; 12 bytes with padding) and `Report.days: Vec<Day>`. Report grows by 24 bytes (Vec header) plus at most 48 bytes heap. The day number (not a weekday) lets the view drop days that are no longer in the future when the cache is old.
- Store line (`Report::to_line`/`from_line`): append `;day:hi:lo:code` parts joined by `,` after the hours, e.g. `...,17:212:61;20789:300:190:0,20790:280:180:2`. `from_line` splits at the first `;`; an old line without `;` parses with `days` empty; a junk days part gives `days` empty but keeps the report. Nothing else is written; still settings and cached forecast only.
- View: `View` gains `days: Vec<DayCell { label: &'static str, icon: Icon, hi: String, lo: String }>`; `view()` takes the local `today` day number from the host and keeps days with `day > today`, max 4. Dock weather widget (`host/dock_widgets.rs`) is untouched.

**Dock weather widget: stays as is.** It is a quick glance (now and the next hours in its popup); the notch page is where the forecast lives. Adding days there would be a second place for the same thing.

## Tests to add

1. `parse_forecast` with a 5 day `daily` block: `hi`/`lo` from day 0, 4 `days` with dates, codes and temps; a null high drops only that day; a missing daily `weather_code` gives no days (hi/lo still read); `forecast_days=1` style reply gives no days.
2. `forecast_path` contains `daily=weather_code,temperature_2m_max,temperature_2m_min`, `forecast_days=5`, and still `forecast_hours=6`.
3. `Report` line round trip with days; an old line without `;` parses with no days and the same hours; a junk days part keeps the report.
4. `view`: labels from day numbers (`2026-12-02` is `Wed`), °F conversion, days at or before `today` dropped (a report cached yesterday shows 3), at most 4.
5. Layout: `days_button(dpi)` is (288, 7, 24, 24) at 96 dpi and scales at 120/144/192; its hit box never overlaps `gear_at`'s box, the eyes box or the title; `header_rects` test still passes.
6. Host state: pressing toggles, the bool survives a tab switch; the button is not hit-testable while `view.message` is set; `days_fx` stops running after `PAGE_TIME` (no frames at rest).
7. Glyph: `Glyph::Calendar` in `ALL` (count 55) passes the existing raster/stroke tests.

## Implement checklist

Read `.agents/skills/rust-best-practices/SKILL.md` first. Smallest complete change; no new setting, window or abstraction.

1. `src/weather.rs`: `Day`, `Report.days`, `DAYS = 4`, the path change, parse, store line, `DayCell` and `view(.., today)`; tests 1 to 4. Use `prayer_tab::day_number` for the date and the shared `Sun..Sat` names (make `prayer_tab`'s `DAYS` a `pub(crate)` module const, do not add a third copy).
2. `src/host.rs` (`refresh_weather` call to `weather::view`): pass the local day number; add `days: bool` and `days_fx: Tween` on the page state; rebuild nothing else.
3. `src/layout.rs`: `days_button(dpi)` and `days_button_at(..)` in the header slot (same slack as the tune disc, clamped so it never reaches 318); test 5.
4. `src/host/notch_clicks.rs`: on Weather with data, a hit flips `days`, retargets `days_fx` (SLIDE, PAGE_TIME), sets `live`, requests a repaint; return true.
5. `src/graphics/glyphs.rs`: `Glyph::Calendar` path, `ALL` grows to 55.
6. `src/graphics/tab_art.rs::weather_page`: draw the disc and glyph by the Look table; draw hours and/or days cells by the Motion rule from `scene` (add `days_fx` value to `NotchScene.fx`); the no-days line. Keep the file under its line ceiling (say so if it must rise).
7. Docs in the same commit: README Weather line (press the calendar for the next days), `graft/src/weather.md`, `layout.md`, `glyphs.md` cards if their symbol lists become wrong.
8. `scripts\verify.ps1` passes; report the exe byte delta. Live check on the second monitor: toggle in Classic and Light, °C and °F, at 100% and 150%; old cache shows the no-days line until the next fetch.

## Mock stills

Static mocks, not app screenshots; glyphs are rough stand-ins. The spec governs.

- [Flow / Classic](weather-days/flow.png): hours, hover, mid switch, days, no days yet, back.
- [Five themes](weather-days/themes.png): hours and days on each surface.
- [Sizes](weather-days/sizes.png): redlines for the button and one day cell.
- Source: [mock_stills.py](weather-days/mock_stills.py) (Pillow, mock only).

## Design review

Accent only on the active button (selected indicator). Capsule grammar: 24 disc (r 12), tile r 14 unchanged. Icon: one outline glyph on the 20 grid. Motion: SLIDE at PAGE_TIME only, frames only while switching. Voice: `Days arrive on next update` (5 words, no end mark like the other in-tile lines). No new setting, timer, request, tooltip, window or dependency.
