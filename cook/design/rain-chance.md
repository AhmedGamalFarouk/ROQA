# Rain from 4 pm (Weather page and Weather card)

Status: spec, ready to build. Designer: Opus 5.5 worker, 2026-12-15.
Source: `reports/modules/12-weather-calendar.md` P4, auto-accepted ("rain probability not now"). So the line says *when* rain starts, from the weather codes ROQA already fetches. It never says "likely" or a percentage, and nothing new is fetched.
Grid: `cook/design/spacing-system.md` and `notch-spacing.md`. This spec adds no new geometry; it reuses the condition line.
Stills: `cook/design/rain-chance/` (`page-classic.png`, `page-light.png`, `redline.png`, `card.png`), from `cook/design/notch-extras-mocks.py`. They are drawn from the code's numbers, not captured.

## The rule (one function, both surfaces)

`rain_from(hours)` looks at the hours the page and card already show (`weather::ahead`, at most the first 4) and returns the label of the first wet one (`Drizzle`, `Rain`, `Storm`, the same test as `rain_soon`), if:
- the hour now is dry (same "now" as `rain_soon`: the row holding `wall`, else `report.code`), and
- the report is not stale (`tile_reads`: younger than `TILE_STALE`, 6 h).

The hour text comes from the same `label` closure that draws the tile, so the line and the tile always say "4 pm" (or "16:00") the same way. It can never name an hour the tile does not show.

## Copy (brand voice: 7 words or fewer, no emoji, no exclamation)

| Surface | When | Text | Words |
|---|---|---|---|
| Page condition line | dry now, an hour ahead is wet | `Rain from 4 pm` | 3 |
| Page condition line | raining now | `Rain` (the condition word, as today) | 1 |
| Page condition line | no wet hour in the hours shown | the condition word, as today (`Clear`) | 1 |
| Page condition line | stale, 6 h or more | `From 9 h ago` (as built in P2) | 4 |
| Card note line | rain within the hour (fresh under 1 h) | `Rain in 40 min. Pack a coat.` (as today) | 6 |
| Card note line | raining now | `Rain soon. Take an umbrella.` (as today) | 5 |
| Card note line | dry now, a later shown hour is wet | `Rain from 4 pm. Take an umbrella.` | 6 |
| Card note line | stale | no line (as today) | |

No period on the page line: it is a live readout in the condition's place, like `Clear`. The card line is a sentence pair like its neighbours, so it ends with a period.

## Page placement (notch Weather tab)

The line replaces the condition word on its own line. Nothing moves.

| Part | Today | With the rain line |
|---|---|---|
| Condition text | x 16, box y 84 to 100, Body 12/400, ink 0.85 (`STRONG`) | same box, same font; ink 1.0 while it names rain (the one changed item gets primary ink, the brand's "current item" tier) |
| Range `H 31°  L 19°` | caption 10.5, secondary, right-aligned to 164 (12 before the tile) | unchanged |
| Hours tile | 176 to 344, y 40 to 112 | unchanged; the wet hour's own rain glyph sits right of the line |

Room (redline): the left zone is 16 to 164 = 148. Measured in Segoe UI Variable: `Rain from 12 pm` 86, `Rain from 16:00` 81, `H 31°  L 19°` 51, worst range `H -12°  L -20°` 61. Line + 8 gap + range must fit 148:
- Fits in every normal case (86 + 8 + 51 = 145).
- If it would not (a three-digit or double-negative range with a long hour label), the **range hides** for that minute, not the line. The range is also in the days tile; the rain hour is the decision line. No ellipsis on the rain line, ever (a cut "Rain from 1…" is wrong information).
- The condition box widens to end at `range_left - 8` (today it is a fixed 96 wide, enough for `Thunderstorm` at 75 but not for every rain line).

## States (see `page-classic.png`, `page-light.png`)

1. **No rain in the shown hours:** as today (`Clear`, range, hours).
2. **Dry now, rain at 4 pm:** `Rain from 4 pm`, primary ink.
3. **Raining now:** `Rain`, as today. We do not say when it stops (codes give no end we trust, and the tile shows it).
4. **Stale (6 h or more):** `From 9 h ago`, no range, hours hidden (`Hours return on next update`), hero at secondary ink. No rain line: old hours are past.
5. **Only 2 (or 3) hours left ahead:** the rule only reads what is there. `Rain from 6 pm` if the 2nd is wet; nothing if neither is. Four hours shown is the most; rain in hour 5+ says nothing.
6. **24-hour locale:** `Rain from 16:00`, from the same label closure.

Light theme: same ink tiers on `#ECEEF2`. Never Lamp: rain is not an accent item.

The line changes only when the view rebuilds (the per-minute page rebuild that already runs while the page shows). No timer, no fetch.

## Card (dock Weather card, `card.png`)

`weather_line` order becomes: rain within the hour (fresh) → raining now → **rain from (new)** → hot → cold → none. One `Item::Note` row as today; `Rain from 4 pm. Take an umbrella.` measures 181 in a 256 content width, so one line. Same stale rule as today (no line past `TILE_STALE`).

## Implementation

| File | Change |
|---|---|
| `src/weather.rs` | `pub fn rain_from(report, wall, offset_min, label) -> Option<String>`: dry-now test shared with `rain_soon` (lift its `wet` closure to a private `fn wet(code)`), scans `ahead(..).iter().take(4)`. `view`: when `!stale` and `rain_from` is `Some`, `cond` = it and a new `View::rain: bool` (for the ink). Tests: dry then wet at hour 2, wet now, stale, 2 hours left, nothing wet, 24 h label. |
| `src/graphics/tab_art.rs::weather_page` | condition text ink `if view.rain { 1.0 } else { STRONG }`; condition box width `range_left - 8 - PAD` (measure the range with the existing text layout); hide the range when the measured line + 8 + range > 148. |
| `src/host/dock_widgets.rs::weather_line` | one more parameter `rain_from: Option<String>`, checked after the wet-now arm: `format!("{from}. Take an umbrella.")`. Update its tests (L1280-1310). |
| `src/host/weather_feed.rs::weather_card` | pass `weather::rain_from(report, wall, local.offset_min, label)` (already has `label`). |
| `README.md` | the Weather line: add "says when rain starts in the hours shown". |

Size: about +600 B (report estimate). No `layout.rs` or `host.rs` growth. No new strings beyond the two formats.

## Owner decisions

None open: the report's decision 5 ("rain probability not now") was auto-accepted. If the owner later wants "60% rain at 4 pm", that is one more Open-Meteo field (`precipitation_probability`) and a second line format; not in this spec.
