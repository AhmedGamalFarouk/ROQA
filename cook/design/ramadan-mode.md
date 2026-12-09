# Ramadan mode

Spec plus mocks. Stills: `ramadan-mode/01-notch-states.png` (five states, Classic), `02-themes.png` (all seven themes), `03-surfaces.png` (dock tile, dock card, notices, Settings card). Source `ramadan-mode/mock_stills.py` (Pillow, stand-ins for the D2D drawing; the Lamp stays `#FFB454`, Light `#9A5200`). No Qibla, no tooltip, no UI Automation, no new timer or thread.

## 1. Idea
The Prayer features, retuned for a fasting day. Same pages, same chips, same sun. Two new times (Imsak, Iftar), one new reminder (Suhoor), one optional tick per day, one optional sound. Off when it is not Ramadan.

## 2. When it is on
- Setting `Ramadan mode`: **Only in Ramadan** (default), **Always**, **Never**. Stored as one small key (e.g. `ramadan=0|1|2`).
- "Only in Ramadan" = Hijri month 9 today. `prayer_os::hijri` already computes the date; `prayer_tab::hijri_text` builds "9 Ramadan 1448 AH". Add one helper that returns the month number from the same raw text (no second calendar call). Read once per date change, together with the prayer page key (`refresh_prayer`).
- Off means the app is exactly as today: no row, no chip, no notice, nothing stored besides the setting.
- Needs the Prayer tab or the Prayer dock tile, like the rest (`refresh_prayer` early-outs without them).

## 3. The two times
- **Imsak** = Fajr minus 10 minutes. Fixed, no setting (owner may ask for one). It follows the Fajr fine-tune because it is derived from the shifted Fajr in `prayer::timeline`.
- **Iftar** = Maghrib (shifted). Same instant, new name while the mode is on.
- Fast = Imsak to Iftar. Progress = elapsed share of that span (0 to 1).

## 4. States
`secs` is today's local seconds. Targets come from `prayer::timeline` with an Imsak entry added in Ramadan mode.
| state | when | hero name / line | track | tick chip |
|---|---|---|---|---|
| Before Imsak | after yesterday's Iftar until Imsak | Imsak / in 1 h 20 min | empty | hidden; caption "Suhoor until 05:00" (secondary ink) |
| Fasting | Imsak to Iftar | Iftar / in 4 h 40 min | Lamp fill, share elapsed | "Mark as fasted" |
| Iftar now | Iftar time, first 60 s (existing `secs < 60` rule) | Iftar / now | full | "Mark as fasted" |
| After Iftar | Iftar until midnight | Imsak / in 9 h 30 min (tomorrow's) | empty | shows today's state |
| Day ticked | any time the day is ticked | unchanged | unchanged | "Fasted today" with check |
After midnight the Hijri day changes and the tick is new and unticked; the chip stays hidden until Imsak. The next-chip dash (Lamp 14 x 3) goes under Fajr when the target is Imsak and under Maghrib when it is Iftar. Current chip highlight is unchanged.

## 5. Surfaces
### 5.1 Notch Prayer tab (`graphics/tab_art.rs::prayer_page`, `prayer_tab::View`)
- Hero (name, countdown) unchanged in place and type (22 bold, 13 semibold); the name and line come from the new target.
- The sun arc (x 206 to 336) is replaced in Ramadan mode by the **fasting strip**, same box: caption row (y 33) "Imsak 05:00" left, "Iftar 17:50" right, 10.5 secondary; track capsule 130 x 6 at y 44 (ink 0.18) with a Lamp fill capsule; tick chip 130 x 22, radius 11 at y 58 (raised 0.08, ticked 0.18).
- Tick chip content: hollow ring 9 px stroke 1.5 plus "Mark as fasted" (ink 0.85) ; ticked: check stroke 1.75 round caps plus "Fasted today" (ink 1.0, 600). Ink only, see Q1. Click toggles; whole chip is the hit area.
- Five prayer chips, Hijri date (header cue) unchanged. The Hijri date line already says Ramadan; no extra badge.
- Reuse: `View` gains `fast: Option<Fast>` (target name, fill, imsak/iftar labels, tick state); `sun_arc` is skipped when it is `Some`; `g.fill`, `g.ink`, `g.accent`, `layout::prayer_chip`, `layout::header_cue`. Chip hit-testing joins the notch click path (`host/notch_clicks.rs`).

### 5.2 Dock Prayer tile
- Glyph unchanged. Text from `dock_widgets::prayer_text`: under an hour "Iftar 42m" or "Imsak 12m", else "Iftar 17:50" or "Imsak 05:00". Fasting-day count is not on the tile.
- The mascot's adhan mood (under 15 min) fires for Iftar and Imsak through the same `SOON_SECS` rule.

### 5.3 Dock Prayer card (`weather_feed::prayer_card`, `dock_menu` items)
- Head: "Iftar in 4 h 40 min" and "9 Ramadan"; "Iftar is now." under a minute (existing wording).
- Sun row stays. Slots: add "Imsak 05:00" first, then the five prayers (six `Item::Slot`).
- Under the slots: note "8 of 30 days fasted" (secondary), then one button row "Mark as fasted" / "Fasted today" using the existing card button row pattern (`action_row`, one primary action per card: it is a plain raised row, not the primary Lamp button, so the card has no Lamp action).
- Tally counts ticked days this Hijri year. Only shown with Fasting tick on.

### 5.4 Notices (existing notice row, `fire_prayer`, `prayer_tab::notice`)
- Imsak, Iftar and Suhoor are `prayer_tab::Event`s from the same list, same `step`, same wait: no new timer. `Event.prayer` gains a kind (Suhoor, Imsak, Iftar) or `lead` plus a small tag; the notice text maps it.
- The Maghrib event in Ramadan mode is the Iftar event: one notice, not two. The sound rule: if Iftar sound is Silent, only the Prayer sound plays as today; otherwise Iftar sound replaces it (never both, never overlapping).
- Pause media at prayer time applies to Iftar (it is the Maghrib moment); not to Suhoor or Imsak. Shared slot rule: a later notice never silently replaces an earlier one, the existing notice queue handles it; Suhoor 30 min and Imsak 10 min apart never collide, Imsak and Fajr do not both announce (Fajr's own notice at its time is kept as today).
- Eyes: adhan mood at Iftar, same as other prayers. No special art.

### 5.5 Settings (Prayer page, route 7, `settings_window/routes.rs`)
One new card "Ramadan" after "Reminders", four rows, same row kinds as the page:
| row | kind | default | notes |
|---|---|---|---|
| Ramadan mode | Combo(170): Only in Ramadan, Always, Never | Only in Ramadan | desc "Imsak is 10 min before Fajr." |
| Suhoor reminder | Combo(170): Off, 15, 30, 45, 60 min | 30 min | before Imsak; same list style as `PLEAD`; ignored while mode is off |
| Iftar sound | Combo(230): Same as prayer sound, Silent, found files | Same as prayer sound | reuses the sound list of `PSOUND`; no new Browse or Test row (Test sound keeps testing the prayer sound) |
| Fasting tick | toggle | on | off hides the chip, the tally and the card row |
Heads-up before the prayer (`PLEAD`) already applies to Iftar: no row for an Iftar heads-up. Rows are editable year round; they only act while the mode is on. Backup/store: `ramadan`, `suhoor`, `isound` keys beside `premind`/`plead`/`psound`; the tick history is one line `fast=<hijri year>:<30-bit mask>`, reset when the year changes (settings only, no copied text, no notifications).

## 6. Copy (7 words or fewer, no exclamation marks, no em dashes, no emoji)
| where | line |
|---|---|
| Suhoor notice | Suhoor in 30 min. |
| Imsak notice | Imsak now. Fast begins. |
| Iftar heads-up | Iftar in 10 min. |
| Iftar notice | Iftar now. Enjoy your meal. |
| Tick chip | Mark as fasted / Fasted today |
| Strip caption before Imsak | Suhoor until 05:00 |
| Card tally | 8 of 30 days fasted |
| Settings | Ramadan mode; Imsak is 10 min before Fajr. / Suhoor reminder; Before Imsak. / Iftar sound; Plays at Iftar. / Fasting tick; Mark each day on the Prayer tab. |

## 7. Colour and the one-accent rule
- Lamp is used only for: the track fill (progress fill, allowed), the next-chip dash (selected indicator, allowed), eyes. Tick chip and its check are ink only. No new colour, no glow (the sun arc and its halo are not drawn in this mode, so the one glow is simply absent; no replacement).
- Exception requests for the owner (Q1, Q2). Nothing here needs one by default.
- Seven themes: surface and ink only change; see `02-themes.png`. Light uses `#9A5200` for the fill and dash and `#14161A` ink; Frosted tint and Liquid glass use the baked tone ladder (raised 0.08, selected 0.18) on the glass, no rim added. Check the 6 px track against Light and the glass bodies: the 0.18 base needs to stay visible (min 3:1 against body is not required for a track, but the fill is Lamp and passes).

## 8. Motion (existing clock and curves only)
- Fill grows on settle 260 ms when the minute value changes; no per-second tick: it moves with the existing prayer refresh (the countdown is minute-granular).
- Tick press: chip fill and check swap on pop 360 ms, check appears with settle. Hero text swap (Imsak to Iftar) cross-fades on settle. Tab and notice transitions stay as they are.
- Fast or reduced motion: x0.6, no overshoot; frames only while a curve runs.

## 9. Edge cases
- No place or polar day: no times, so no Ramadan surfaces; the existing message page shows.
- Fajr shifted past a neighbour: Imsak follows `timeline`, which already handles neighbour days.
- High latitudes (Fajr capped): Imsak follows the capped Fajr; no extra rule.
- The tick belongs to the Hijri day shown on the page (Umm al-Qura, midnight change). Toggling a tick on a day outside Ramadan is impossible: the chip does not show.
- DST night: inherits the existing neighbour-day `shortcut`.

## 10. Code reuse map
`prayer.rs::timeline`; `prayer_tab.rs` (`Event`, `events`, `step`, `notice`, `countdown`, `view`, `View`, `hijri_text`); `prayer_os::hijri`; `host/notices.rs::{refresh_prayer, fire_prayer}`; `host/dock_widgets.rs::prayer_text`; `host/weather_feed.rs::prayer_card`; `graphics/tab_art.rs::prayer_page`; `settings.rs` (`prayer_*`, `LEADS`); `settings_window/routes.rs` route 7; `host/notch_clicks.rs`. Ceiling note: `tab_art.rs` and `routes.rs` are large; check the 2,500 line gate.

## 11. Worker notes
Tests: Imsak equals shifted Fajr minus 10; mode gate for month 9 and the three settings; state table at boundaries (Imsak, Iftar, 59 s, midnight); Iftar and Maghrib produce one event; tick mask round trip and year reset; hijri month helper on Latin and Arabic digits. Live check on the second monitor: notch tab, tile, card, notices, themes.

## Open questions for the owner
1. Fasting tick: ink only (recommended), or Lamp for the ticked state as a selected indicator?
2. Iftar moment: no accent exception drawn. Want the sun to set on the track end at Iftar (one-time, uses the allowed prayer sun)?
3. Imsak lead fixed at 10 min, or a setting (Fajr, 5, 10, 15)?
4. Iftar sound: "Same as prayer sound / Silent / a file" is a single list. Should Iftar have its own Browse and Test buttons?
5. "Only in Ramadan" follows Umm al-Qura, which can differ by a day from your local moon sighting. Is "Always" enough as the override, or add a start-day nudge?
6. Fasting tick default on, or off until the owner turns it on?
