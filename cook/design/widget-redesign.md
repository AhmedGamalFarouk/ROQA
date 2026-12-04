# Widget redesign: the Limits experience for every widget (design spec, 2026-12-02)

Designer spec for an implement worker. Build to this; do not redesign. DIP unless marked. No code, product delta 0 B.
Reference, already built, not touched here: `limits-rework.md` (Limits popup, Refresh row, captions, hover never reads, click opens). Owner decisions in `widgets-mixed.md` stay as they are (card shell 304 wide, radius 40, tile radius 14, voice lines, Today tab, no resting tile capsule, no loops).
Brand rules kept: accent only on the one primary action, progress, today, sun; ink for recovery actions; 7 words or fewer; no em dashes.

## Stills (source `widget-redesign/mock.html`, 2x, headless Chrome)
| still | shows |
|---|---|
| `widget-redesign/states.png` | Weather W1 to W7 (fresh, stale, updating, failed with last-known, no report, no city) and Prayer P1 to P4 |
| `widget-redesign/local.png` | Calendar C1 to C2, Water A1 to A2, System S1 to S2, Timer T1 to T3, Moon M1 to M2 |
| `widget-redesign/flow.png` | rest, hover glance, click after hover (stays), click Refresh (Weather tile) |
| `widget-redesign/themes.png` | failed Weather, Prayer without a city, paused Timer in Classic, Midnight, Light |
| `widget-redesign/notch.png` | the notch pages that share the states (N1 to N8) |
Re-render: `chrome --headless=new --force-device-scale-factor=2 --hide-scrollbars --window-size=2100,1300 --screenshot=<png> "mock.html?v=states|local|flow|themes|notch"`. The mock approximates glyphs; the real ones are `graphics/glyphs.rs`. Frosted tint and Liquid glass take the polish values with the same fills (secondary button ink 10 %, hover 16 %), as Limits did.

## 1. Verified inventory (from source, 2026-12-02)
| surface | where | data | network or process |
|---|---|---|---|
| dock Weather `Button::Weather` | `dock.rs:305`, popup `dock_widgets.rs:366` | `Feed.report`, cached in the store (`wxdata`) | Open-Meteo, one worker (`weather_os`) |
| dock Prayer `Button::Prayer` | same | computed offline from the held place (`prayer::timeline`) | none; the place comes from the Weather feed |
| dock Calendar `Button::Calendar` | same | local clock, `widgets::month_grid` | none |
| dock Water `Button::Water` | same | store (`water_today`, `water_cfg`) | none |
| dock System `Button::System` | same | `widgets::request_system`, sampled only while open | one short thread per second while open |
| dock Timer `Button::Timer` | same | `timer_chip`; the tile exists only while a chip exists | none |
| dock Moon `Button::Moon` | `menus.rs:249` | `pages.moon`, local maths, Hijri from Windows | none |
| notch Weather, Prayer, Timer pages | `graphics/tab_art.rs`, `notch_clicks.rs` | the same state as the dock | as above |
| notch Today (Water, Date, System) | `tab_art.rs:454` | local, System live while the page is open | none |
Out of scope as asked: Media, Shelf, notifications, command center, Battery, Volume, Brightness, Limits (reference). Limits and the volume, brightness and command popups keep their click rule.

## 2. The contract (same experience, not same content)
| input | result | may start a read? |
|---|---|---|
| pointer rests on a tile (existing hover delay) | the card opens with last-known data at once | no |
| click a tile, Moon included | the card opens at once (no hover wait). If the glance is already showing it stays: the press is not a dismissal and the release only cancels a pending close. A click never toggles a card closed | no |
| click the card's one action | as below, card stays open | Weather and Prayer Refresh: one weather read, nothing else |
| pointer leaves tile and card | closes after the existing 180 ms | a running weather read is not cancelled (it is a plain HTTP worker; its answer still refreshes the tile) |
| Esc, outside click | as every dock popup today | n/a |
Priority: card action > tile click > hover. Which widgets get one action: only where there is something to fix.
| widget | its one action | why |
|---|---|---|
| Weather | `Refresh` (shown only when needed) and `Set city` (no city) | network data can be stale or fail |
| Prayer | `Refresh` and `Set city` only in the no-place states | times are computed; only the place can be missing |
| Calendar | month arrows and `Today` (as built) | nothing to refresh |
| Water | `Add a glass` / `One more`, the round minus (as built) | the useful action already exists |
| System | none (deliberate no-op) | live while open; a Refresh would be decoration |
| Timer | `Pause` / `Resume`, `Add 5 min` / `Cancel` (as built) | already the obvious actions |
| Moon | none (deliberate no-op) | pure date maths |
No local or time-only widget gets Refresh. No new setting, no new surface.

## 3. What the code does today (gaps found)
1. A click after hover closes the card. `press_button` sends every widget and Moon to `toggle_popup` (`menus.rs:744-747`), and `hover_popup_message` treats a press on the card's own button as a dismissal that sets `swallow_up` (`menus.rs:102-119`). Only Limits was changed (`open_limits`, `menus.rs:236`, and the exception at `menus.rs:91-101`).
2. A click on a Timer tile that is shrinking away, or the end of a timer while its card is open (Cancel, or finish), shows a lone `Not available` row (`widget_rows`, `dock_widgets.rs:544-546`, refreshed by `press_widget` and by `refresh_widget_readings` every tick).
3. The Weather card never says how old it is. `weather::view` gives the age only to the notch footer, and only past an hour (`weather.rs:737`); a failed refresh with a kept report is invisible (`last_fail` is ignored once a report exists). The hour band is the list at fetch time, so a two-hour-old band begins in the past.
4. A dock Weather tile asks for a report hourly even when the user is away: `Ctx.open` is true for a dock tile (`host.rs:2106-2107`), and `Feed::wants` skips the idle check for `open` (`weather.rs:631`).
5. The Weather page text is rebuilt only while the notch Weather tab is on (`host.rs:2124`, `self.pages.tabs.on(Tab::Weather)`), so with that tab off in Settings and the dock tile on, the tile reads `--` and the card is empty although the feed runs.
6. No way to retry after a failure: the feed backs off 15 min, then an hour (`weather.rs:583`), and Prayer's `Couldn't load your location` has no action at all. The notch has only `Set city`, shown for `set_city` states.
7. `visible_dock_widgets()` is called 11 times across `refresh_weather`, `refresh_prayer`, `widget_moods`, `refresh_widget_readings`; each call builds the Timer chip (`timer_chip` then `Pages::timer_view`) and runs on every wake.
8. A System card opened by click after hover would restart sampling (`show_widget_popup` resets `pages.system`, `dock_widgets.rs:304-309`); with fix 1 it no longer does.

## 4. Visual spec (cards: 304 wide, content 252, top 18, bottom 20 as built)
New or changed blocks. Everything else is unchanged.
| block | height | look |
|---|---|---|
| status line (Weather only) | 26 (`Item::Note`) | 12/400, ink 70 %, leading, tabular, **no period** (a readout, like the Limits captions). Sits under the Hero, above the voice line. Absent when the report is fresh |
| `Refresh` button (cards) | 44 (36 + 8 gap) | full content width, capsule radius 18, fill ink 10 % (hover 16 %), glyph `Glyph::Refresh` 16 + `Refresh` 13/600 ink, centred as one group. Busy: `Updating...`, glyph and text ink 45 %, fill ink 5 %, no hover, click ignored |
| `Set city` button | 44 | same capsule, label only, `Set city` |
Accent: none on these. Water Add and Timer Pause / Resume stay the Lamp primaries. In the card layout the recovery action is always the last block, as Water's and Timer's buttons are.
Item kinds (reuse, add nothing new where one exists):
- `Item::Refresh(busy)` is reused for the card Refresh (today the Limits row). `card::height` gets `Refresh(_) => 44` and `card::layout` gives it one full-width rect like a lone `Widget`; `graphics/card.rs::draw` gets an arm (the Limits row arm in `graphics.rs:627` is a list row and stays).
- `WidgetAction::SetCity` is the only new action (`dock_menu.rs:128`), drawn by the existing secondary-pill branch of `card.rs` draw (`Item::Widget`, not in the primary list).
- Status line: `Item::Note`. Failed, stale and updating are text, not a new kind.
Because a card's row kinds change between states (a Refresh row appears and disappears), the popup must update with `Menu::relist`, not `update_rows` (`dock_menu.rs:879` falls through to `relist` itself when kinds differ, so `refresh_widget_popup` can keep calling `update_rows`).
Card heights (DIP, window = panel + 16): Weather fresh with a voice line and four hours 194 (as today); Weather stale with status, voice line, hours and Refresh 264, window 280; no-report card 138; Prayer 256; Calendar 306 (largest, already handled); Water 184; System 214; Timer 224. All are cards, so `fit_dpi` already shrinks one that would be taller or wider than the work area (`dock_menu.rs:543`).

## 5. Weather
States (dock card; the notch page has its own, section 8):
| id | condition | card |
|---|---|---|
| W1 | report, under 1 h, no failure | Hero, voice line, hours. As today |
| W2 | report 1 h or older, no failure | status `Updated 2 h ago`, voice line, hours still ahead, `Refresh` |
| W3 | a read is running, report kept | status `Updating...`, rest as before, `Updating...` button inert |
| W4 | `last_fail` set, report kept | status `Failed, 23 min ago`, rest as before, `Refresh` |
| W5 | no report, no failure, configured | `Head "Weather"` caption `Loading...`, note `Loading the weather.`, `Refresh` (busy while a job runs) |
| W6 | no report, failed | note `No weather yet. Trying again soon.`, `Refresh` |
| W7 | not configured, or `Fail::Unlocated` | note `Set a city for local weather` or `Location not found`, `Set city` |
Never blank or dim the numbers (Limits rule): stale and failed data keep full ink; the status line is the whole signal.
Age wording: one shared helper with Limits. Promote `limits.rs::age_text` (`limits.rs:676`: `N min ago` from 1 minute, `N h ago`) to a shared `pub(crate) fn ago(age: u64) -> String` and use it for the weather status; keep `weather.rs::age_text` (hour or more) for the notch footer so the footer text does not change.
Hour band, last-known only: `fn ahead(report, now_wall, offset_min) -> &[Hour]` in `weather.rs`, pure. Each hour keeps its own start (`Hour::at`, Unix seconds, from the reply's `utc_offset_seconds`, so the city's zone and any gap count, not the PC's); an hour is ahead when it starts after `now_wall`. A report cached before the start was kept (`at` 0, the line has no fourth field) reads by position as before: entry `i` begins `i + 1` hours after the report's local hour in `offset_min`. Known limit: one offset for the six fetched hours, so an hour past a DST change inside them can be an hour out (upgrade: `timeformat=unixtime`). Empty result: no band block (the card gets shorter, no blank slot). `widget_rows` uses it for the card; the notch page keeps its `Report.hours` (it already shows the footer age). The card's `Rain in N min` line is read from the same hours, so it shows only for a report under an hour old. A failed read that resolves a different place (beyond 0.1 degree) drops the old place's report, so its forecast never reads under the new name; Prayer keeps the new coordinates.
Tile: reads `--` once the report is older than `TILE_STALE = 6 h` (new const in `weather.rs`, used at `dock_widgets.rs:159-171`); the card still shows the last-known data with its status. Under 6 h the tile keeps the last temperature as today.
Refresh (manual read):
- `Feed::refresh_now(now, detect, city) -> Option<Job>` (pure, `weather.rs`): `None` while a job runs inside `DEAD` or inside `MANUAL_COOLDOWN = 30 s` of the last manual start; otherwise it clears `blocked_until` and returns `start(..)`. A failed manual read still sets the normal back-off for passive reads. Click inside the cooldown does nothing (same known shortcut as Limits: no feedback; owner decision below).
- The host method `weather_refresh()` (next to `refresh_weather`, `host.rs:2078`) calls it and `weather_io.spawn`, falling back to `request_failed` like the passive path.
- Routing: `Event::Choose(Item::Refresh(_))` (`menus.rs:168`) goes by the popup's `hover_hit`: Limits to `start_limits`, Weather or Prayer to `weather_refresh`.
- The card shows Refresh only in W2 to W6 (`Feed::refresh_shown(wall) = report none, or age >= 1 h, or last_fail some`), so a fresh card is as small as today.
No surprise network: hover and click-open start nothing. The only new read is the Refresh click. The existing passive policy is unchanged except for finding 4:
- Seam: add `tile: bool` to `weather::Ctx` (a shown dock fits the Weather tile) and in `Feed::wants` use `limit = if open || tile { OPEN_STALE } else { BACKGROUND }` and `open || !idle()`. Host: `open` = the notch Weather page is open and nothing else: a dock card (opening, showing or closing) never bypasses idleness; `tile` and the Prayer tile's demand come from `fitted_dock_widgets()` (the tiles `fit_widgets` leaves on a visible dock), so a tile the settings ask for that no shown dock fits, or one on a hidden dock, asks for nothing. The notch policy is separate and unchanged. A dock tile alone keeps data at most an hour old while the user is around and asks for nothing while they are idle. Test with a pure `wants` case.
Weather page text for the dock must not depend on the notch tab: the gate in `refresh_weather` is `(self.pages.tabs.on(Tab::Weather) || fitted_tile)`, where `fitted_tile` is `fitted_dock_widgets()[0]`.

## 6. Prayer
| id | condition | card |
|---|---|---|
| P1 | times known | as today (`Asr in 12 min`, Hijri right, sun line, five rows). `Asr is now.` under a minute. No status, no Refresh |
| P2 | no place, a read runs or is pending | `Prayer` caption `Loading...`, note `Finding your location…` (existing copy), `Refresh` (busy while running) |
| P3 | last read failed | note `Couldn't load your location` or `Retrying location lookup…`, `Refresh` |
| P4 | not configured or `Unlocated` | note `Set a city for prayer times` or `Location not found`, `Set city` |
Last-known: the place is persisted (`wxplace`), so a start offline shows the five times at once; nothing to cache or age. Hijri unavailable leaves the right caption empty (as today). Prayer's Refresh is the same weather read as Weather's (the feed is shared), with the same cooldown and routing. Method, shift, lead and sound settings: untouched.
Seams: `refresh_prayer` (`notices.rs:457`, messages at `:497-503`) already knows the state; add `PrayerView.action: None | SetCity | Refresh` next to `set_city` (`prayer_tab.rs:136`) so `widget_rows` and the notch page read one field.

## 7. Calendar, Water, System, Timer, Moon
Calendar (C1, C2): unchanged content, header, `Today` capsule when browsing, `week_sunday`. The only change is the click rule. Clicking the tile while the glance shows keeps the month you are browsing (the keep-glance path never runs `show_widget_popup`, which sets `pages.month = None`).
Water (A1, A2): unchanged (pips, voice line, `Add a glass` / `One more`, minus, goal and units). Instant from the store. The tile click opens the card; it never adds a glass.
System (S1, S2): the card reads fresh data only. Last-known is not used: instantaneous meters older than a few seconds are false, so a new open honestly starts at `Measuring.` (about one second for Processor and Network; Memory and Disk land with the first answer). Per-row `Unavailable` after the second sample is as built. Settings (`disk_drive`, `net_bits`) unchanged. Deliberate no-op: no Refresh, no Task Manager link (would be a new surface; owner can ask).
Timer (T1, T2, T3): unchanged card. New: the end state. When the chip is gone while its card is open (Cancel pressed, or the timer finished), the card eases closed (`set_open(false)`, settle 180) instead of showing `Not available`; a finish still opens the notch (`complete_timer`). A click on a leaving Timer tile opens nothing. Seam: `refresh_widget_popup` (`dock_widgets.rs:356`) and `show_widget_popup` (`:304`) return or close when `widget_rows` is empty for Timer; the generic `Not available` fallback (`:544`) is deleted for widgets.
Moon (M1, M2): unchanged list popup (250 wide, radius 23 kept). Hijri unavailable already leaves a blank third line and drops the Hijri month row; the mock shows it. New: the click rule, and `Item::Moon` joins `fit_dpi` (`dock_menu.rs:546`) so the hero list shrinks on a short high-DPI screen like a card.

## 8. Notch (only where the states apply)
- Weather page (N1 to N4): the footer already reads `Open-Meteo · updated 2 h ago` (N1, kept). New: with a kept report and a failed refresh the footer reads `Open-Meteo · failed, 23 min ago` (N2; `weather::view` footer, the only new string). No message state with data gets a button. With no data, the chip under the message is `Refresh` for loading and failed (N3) and `Set city` for no city (N4, as today).
- Prayer page (N5, N6): the same chip slot: `Refresh` for `Couldn't load your location` and the loading states (inert, ink 45 %, while a read runs), `Set city` as today for no city.
- Seams: `layout.rs:591 page_button` slot is reused; `tab_art.rs:330 message(text, set_city)` takes the action kind (`None | SetCity | Refresh(busy)`); `notch_clicks.rs:396-397` counts the button for any message state with an action, and the click at `:449` routes `Refresh` to `weather_refresh()` and `SetCity` to `open_settings()` + `focus_city()` as today.
- Timer page (N8) and Today tab (N7): local or live while open. No status, no Refresh. Today's System tile draws three empty tracks until the first sample, then Lamp fills; an unavailable source stays an empty track (same look as 0 %), a known small ambiguity left as built.

## 9. Work and performance
No new thread, timer, font or dependency. Frames only while a tween runs (the card open and close curves are unchanged).
Avoidable work, exact seams:
1. `visible_dock_widgets()` is built 11 times per wake (`host.rs:2088-2107`, `notices.rs:467-472`, `dock_widgets.rs:553,565`, `dock_widgets.rs:126`, ...), each time running `timer_chip` (`Pages::timer_view`, `Timers::view`). Compute once at the top of the wake (field `shown_widgets: [bool; 6]` set where `refresh_widget_readings` starts, or at `host.rs:~4090` before `refresh_dock`) and read the field. Order matters: the Timer chip tween is read through `chip_shown(now)`; set it once with one `now`.
2. Weather: finding 4 (idle fetches from a dock tile) and `ahead()` replaces nothing at fetch time (pure, per card build).
3. `refresh_widget_readings` rebuilds six `String`s and calls `prayer_os::local_now()` on every wake (`dock_widgets.rs:164-209`). Gate it on a key (clock minute, `weather.rev`, water count, Timer second, settings revision, shown mask); not required for the redesign, listed so the worker measures first and fixes only if it shows in a trace.
4. System sampling spawns one named thread per second while the card or Today is open (`widgets.rs:92-116`). Unchanged here (bounded to open time); flagged because AGENTS says no per-event threads. A parked worker would be a separate change.
5. Nothing new runs while a card is closed: Weather, Prayer, System keep their early returns.
New allocations per card build: one status `String`, one `Vec<Hour>` view (a slice, none).

## 10. Build stages (each passes `scripts\verify.ps1`; report the exe byte delta)
1. Click rule (`menus.rs`, `dock_widgets.rs`): `keeps_glance(button)` for the six widgets and Moon (not Quick, Volume, Brightness), used at `menus.rs:91-101` and by a generalised `open_limits` renamed `open_popup`; `press_button` routes widgets and Moon to it (`:743-747`); the `swallow_up` branch (`:102-119`) keeps only Quick, Volume, Brightness. `show_widget_popup`: no popup for Timer without a chip. Timer end state closes. Delete the `Not available` fallback. Cache `visible_dock_widgets` (section 9.1). Tests: section 11 source rows 1 to 4.
2. Feed (`weather.rs`): `ago()` shared, `Feed::refresh_now`, `refresh_shown`, `ahead()`, `Ctx.tile`, `TILE_STALE`, footer failed string. Pure tests. No UI yet.
3. Card UI (`dock_menu.rs`, `dock_menu/card.rs`, `graphics/card.rs`, `host/dock_widgets.rs`): `Item::Refresh` in cards, `WidgetAction::SetCity`, the status line, `widget_rows` for Weather W1 to W7 and Prayer P1 to P4, event routing (`menus.rs:168`), `weather_refresh()`, tile `--` after 6 h, Weather page built for the dock tile, `fit_dpi` includes `Item::Moon`.
4. Notch (`tab_art.rs`, `notch_clicks.rs`, `prayer_tab.rs`): chip action kinds and the footer string.
5. Docs: update `AGENTS.md` anchored-interactions line only if it names toggle clicks (it does not today); update the `limits-flow.png` still caption C ("a second click closes it" is out of date: built behaviour is stay open).
6. Live pass on the second monitor (section 11).

## 11. Check matrix
Source-level (unit or pure tests, no live input):
| # | check |
|---|---|
| 1 | `keeps_glance` is true for the six widgets, Moon and Limits and false for Quick, Volume, Brightness; a press on its own tile with a glance showing is not a dismissal and sets no `swallow_up` (extend the existing Limits press test) |
| 2 | `open_popup` with the same `hover_hit` showing clears `close_at` and builds nothing; a second popup of another widget replaces the first |
| 3 | Timer: no popup opens without a chip; `widget_rows` for Timer after the chip is gone is empty and the popup closes; no widget ever shows a lone `Not available`; once ended the card stays out while the pointer rests on its tile (`Menu::end`, never reopened by hover), takes no press while it eases out, and a later timer opens a new card |
| 4 | Calendar: keep-glance leaves `pages.month` and `pages.system_opened` untouched (no month reset, no sampling restart) |
| 5 | `Feed::wants`: dock tile alone, idle user, report 2 h old gives false; user around gives true; an open notch page gives true even when idle, a dock card (open or closing) never does, a tile no shown dock fits is no demand; `BACKGROUND` still 3 h without a tile |
| 6 | `Feed::refresh_now`: none while in flight or inside 30 s; clears the back-off; a late answer of an older id is ignored (`finish`) |
| 7 | Status table: fresh (59 min), stale (61 min, 3 h, 2 d), updating, failed with kept report (min and h wording), no report loading and failed, unconfigured, `Unlocated`; Refresh present exactly in W2 to W6 |
| 8 | `ahead()`: skips past hours, keeps the first future hour, handles midnight and a `:30` offset, empty band leaves no block; by real start: a gap row, another city's zone and a cached report without starts (position fallback), the line round-trips with and without the fourth field |
| 9 | Tile reading: temperature under 6 h, `--` at 6 h or more, `--` with no report |
| 10 | Weather page for the dock tile is built with the notch Weather tab off |
| 11 | Prayer: action field per P1 to P4; Refresh routes to the weather read, `Set city` to Settings; a press and a release on the same enabled chip or button are both needed (dock card `Menu::armed`, notch `Surface::recovery_press`), never a release alone |
| 12 | Card layout: `Refresh` block height 44 and full width; every card fits `fit_dpi` at 100, 125, 150, 200 % on 1280 x 600 and on a 600 wide portrait work area (extend `a_tall_card_shrinks_to_the_work_area_and_a_roomy_one_stays`); Moon hero list fits the same way; a card also fits the space above its own dock (`room`), not only the work area |
| 13 | Notch message states: chip kind per state (Weather loading, failed, unset; Prayer loading, failed, unset), inert while busy; click maps to Refresh or Settings |
| 14 | `visible_dock_widgets` runs once per wake (a counter in a test build) |
| 15 | Copy: every new string is 7 words or fewer, no `!`, no em dash, no emoji, captions without a period, notices with one |
Live, second monitor (`scripts\run.ps1 start -Test`), not provable by unit tests:
| # | check |
|---|---|
| L1 | Hover each of the seven tiles: card at once, nothing launched (no network trace for Weather hover on a fresh report, no Windows process) |
| L2 | Hover, then click the same tile: the card stays (Weather, Prayer, Calendar, Water, System, Timer, Moon); click with no hover opens at once; the other docks' popups and Volume, Brightness, Quick unchanged |
| L3 | Weather: go offline (disable the adapter), wait for a stale state, open the card: last-known data, `Updated N h ago`, `Refresh`; click Refresh offline: `Updating...` then `Failed, ...`; go online, Refresh: the card and the tile update |
| L4 | Weather with the notch Weather tab off in Settings: tile and card show data |
| L5 | Idle for 10 minutes with only the Weather tile shown: no new Open-Meteo request (watch with a proxy or the Application log) |
| L6 | Prayer without a city: `Set city` opens Settings on the city field; offline start with a stored place: five times show at once |
| L7 | Timer: Cancel from the card closes it softly; let a timer finish with the card open: the card closes and the notch opens; the leaving tile does not open an empty card |
| L8 | System: open twice by click: `Measuring.` for about a second each time only when freshly opened, never on a keep-glance click |
| L9 | Short high DPI: a 1280 x 600 monitor at 200 % and a 600 wide portrait one: the stale Weather card (280 DIP window), Calendar and the Moon list fit and Refresh is visible and clickable |
| L10 | Five themes (Classic, Midnight, Light, Frosted tint, Liquid glass), narrow dock, RTL, 100 to 200 % DPI, fast motion; stale and failed Weather; Refresh hover and busy |
| L11 | Notch Weather and Prayer message pages: chip is Refresh or Set city by state; Refresh starts exactly one read |
| L13 | Press Refresh or Set city and release off it (or press elsewhere and release on it): nothing starts; press and release on it: one read. Same on the dock card and the notch pages |
| L12 | Interaction ownership: a Weather card opened from the second monitor's dock stays on that monitor; tuck and visibility rules unchanged while a card is held |

## 12. Preserved on purpose, not changed
Card shell and radius, tile and hover chip grammar, Lamp rule, voice lines (`water_line`, `weather_line`, `system_caption`), eye moods, Today tab layout, settings (units, week start, net bits, disk drive, prayer method, water goal), Timer ticking rules (`dock_timer_ticks`), System sampling only while open, the Moon list shape, Limits and all non-widget popups, `ROQA ignores Windows animation setting`, no tooltips, no Narrator or UI Automation.

## 13. Decisions for the owner (defaults chosen; say if you disagree)
- A click inside a Refresh cooldown (30 s) gives no feedback, same as Limits.
- The Weather tile reads `--` after 6 hours without a refresh.
- No System or Moon action (Task Manager, copy) was added.
- A dock Weather tile no longer fetches while you are idle (it did, hourly); the data may be up to an hour old when you return until the next minute tick refreshes it.
Not doing: Refresh on local widgets, a stale marker on Prayer, a System last-known, per-widget settings, new widget kinds, a parked System worker (flagged only).

## 14. Self-review (cook/RUBRIC.md)
Shape 8.6 (capsule buttons and rows, no outline). Colour 8.6 (accent only on the existing primaries; recovery actions are ink). Motion n/a (reveal and close curves reused; no new tween). Icon set 8.5 (one stroke 1.75, `Glyph::Refresh` reused). Typography 8.5 (status line is the Limits caption). Coherence 8.7 (one Refresh path, one age wording, one click rule across seven tiles). Weak spots: the status line sits under the Hero as plain text, not a header caption (Weather has no header), and the Today tab keeps an ambiguous empty System track.
