# Online notes

Design handoff, 2026-12-01. Mode: Operate. Ready for implementation. Authority: AGENTS.md, cook/brand/BRAND.md, checked against `src/weather.rs`, `src/weather_os.rs`, `src/limits_os.rs`, `src/host.rs::refresh_weather` and `src/settings_window/routes.rs`. No production code changed.

## What it does

Every Settings control that makes something leave the PC says so in its existing caption line: what goes out, to whom, how often, and how to stop it. One note on About states that nothing else goes online. No new control, page, kind, colour or setting.

## Audit: what leaves the PC

Grep of `src` for WinHTTP, URLs, sockets, `CreateProcess`, `ShellExecute`, `Geolocator`. ROQA has one HTTP client (`weather_os::get`, WinHTTP over 443, OS proxy and TLS) and two hosts, both Open-Meteo. No update check, lyrics, telemetry, crash upload, icon or art fetch exists.

| feature | what is sent | to whom | when | off switch |
|---|---|---|---|---|
| Weather forecast | latitude and longitude (4 decimals, about 11 m), fixed query | `api.open-meteo.com` | Weather tab or Weather dock widget on, a notch visible, place known: at most hourly while the Weather page or widget shows, every 3 h otherwise and only when you are not idle; 15 min then 1 h back-off on failure | Detect off and city empty, or Weather tab and widget off |
| City lookup | the typed city name | `geocoding-api.open-meteo.com` | only when no place is held yet (first run, city changed, detect fell back) | leave Weather city empty |
| Detect location | nothing by ROQA; asks the Windows location service, which follows Windows' own Location privacy switch | (Windows) | each new session's first weather job | Detect location off |
| Prayer place | same as City lookup / Detect; prayer times themselves are computed on the PC (`prayer::times`) | Open-Meteo | with Weather off, one lookup only if no place is held, never a forecast refresh (`feed_wanted`) | same as Weather |
| Limits: Codex | runs the user's own `codex app-server`, which asks OpenAI for the account's rate limits | OpenAI (via Codex) | on manual refresh or when a reading is 15 min stale and the list is shown | Run Codex on refresh off |
| Limits: Antigravity | runs the user's own `agy -p /usage`, which asks Google | Google (via agy) | on refresh, answer kept 5 min | Run Antigravity on refresh off |

Fully offline (checked): Claude limits (reads its local status file), media and album art (Windows media session), clipboard and Clipboard QR, Shelf, Places and drives, timer, water, calendar, system stats, notifications mirror, backups and diagnostics (local files), dock and apps. Opening a pinned link or app hands it to Windows; that is the user's own action, not ROQA sending anything.

**Offline list: yes, but as one sentence, not a list.** The captions alone cannot say "and nothing else is sent", which is the reassuring half. A list of eleven offline features would be noise and would go stale. One Note row on About carries it.

## Captions (exact text)

All use the existing row caption (second line under the label, `pal.dim`, Segoe UI Variable Text 12/400). Each sentence is 7 words or fewer, sentence case, ends with a period, no exclamation mark, no em dash. A caption describes what the control does, so it is static: the same text when on or off.

| page / card / row (id in routes.rs) | today | new caption |
|---|---|---|
| Weather / Location / Detect location automatically (`DETECT`) | "" | `Shares your location with Open-Meteo. Hourly at most.` |
| Weather / Location / Weather city (`CITY`) | `Leave empty for no weather` | `Looked up once on Open-Meteo. Leave empty for no weather.` |
| Prayer / Reminders / Prayer reminders (`PRAYER`) | "" | `Worked out on this PC. Uses the Weather location.` |
| Limits & agents / Limits / Permissions / Run Codex on refresh (`LIMCODEX`) | "" | `Codex asks OpenAI for your limits.` |
| Limits & agents / Limits / Permissions / Run Antigravity on refresh (`LIMAGY`) | "" | `Antigravity asks Google for your limits.` |
| About / new card `Online` (after the `ROQA` card), one `Kind::Note` row with id `LABEL` like the ROQA card | none | `Only Weather and Limits go online. The rest stays on this PC.` |

Why no caption on: Temperature units (offline); Weather tab / Prayer tab rows and the dock widget switches (the off switch lives on the Weather page; repeating it four times is clutter); Show AI limits in the dock and the Claude statusline rows (offline).

"Hourly at most" is the honest upper bound (hourly while shown, 3 h in the background). "Once" on the city is true for a held place; a city change or a failed detect looks it up again, which reads as the same "once per city" to a user.

## States

| state | what shows |
|---|---|
| Detect on, city set | both captions as written (`weather-classic.png`) |
| Detect off, city empty | same captions; nothing is requested at all (`configured` false). The city caption already tells them this is the off state (`weather-light-off.png`) |
| Codex on, Antigravity off | both captions, unchanged by the switch (`limits-classic.png`) |
| Compact window (< 720 wide), 125% | captions wrap inside the row; `place.rs` already grows a row for a wrapped caption (`limits-compact-light.png`) |
| High contrast | captions use `COLOR_GRAYTEXT` through the existing palette; nothing new |
| Settings search | captions and Note rows are not indexed (`search.rs`), so results do not change |

No notch, dock or notice change. The notch Weather footer `Weather by Open-Meteo.com` stays as is.

## Themes

Only surface and ink change; captions are `pal.dim` (= theme `glyph` token) in every theme, never accent.

| theme | caption ink | still |
|---|---|---|
| Classic | glyph token on `#000000` body | `weather-classic.png`, `limits-classic.png`, `about-classic.png` |
| Light | glyph token on `#ECEEF2` | `weather-light-off.png`, `limits-compact-light.png` |
| Midnight | glyph token on `#0B1020` | `prayer-midnight.png` (mock tokens approximate) |
| Frosted tint, Liquid glass | glyph token over the opaque baked settings body | same layout as Classic |

Stills: `cook/design/online-notes/*.png`, made by `cook/design/online-notes/mock_stills.py` (reuses the settings-redesign renderer; it also asserts the 7-word rule on every new sentence).

## Implement checklist

1. `src/settings_window/routes.rs` only: set the five caption strings in the table on `DETECT`, `CITY`, `PRAYER`, `LIMCODEX`, `LIMAGY`.
2. Same file, About page (route 9): add `Card { label: "Online", rows: &[r(LABEL, Kind::Note, "Only Weather and Limits go online. The rest stays on this PC.", "")] }` right after the `ROQA` card. No new id, kind or constant.
3. If `window_tests.rs` or a layout test pins row heights or caption text for these pages, update the expectation (rows with a caption are taller, as Pause media already is).
4. Check at 100% and 150%, Classic and Light, wide and compact (second monitor, `scripts\run.ps1 start -Test`): no caption clipped, no overlap with the switch or the city edit.
5. README: if it has a privacy or "what goes online" line, make it match this table in the same commit (AGENTS.md rule).
6. `scripts\verify.ps1`; report the exe byte delta (expected under 300 B, strings only).

Do not: add a link, an info icon, a tooltip, a new page, or dynamic caption text; do not change any network behaviour in this change.
