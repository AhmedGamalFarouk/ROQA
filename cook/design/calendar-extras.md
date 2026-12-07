# Calendar extras (dock Calendar popup)

Mock: `calendar-extras.svg` (three states side by side: one day picked, a range, week numbers on).
Brand: `cook/brand/BRAND.md`. Nothing here adds a motion curve, a window, a thread or a timer.

## What the owner gets

1. Click a day: it is selected (Lamp ring) and a line under the grid says how far it is.
2. Click a second day: the two days and everything between are a range; the line gives the days between.
3. A selected day from today on has a "Remind me" button: the existing reminder box opens, set for that day.
4. That day's waiting reminders are listed under the line.
5. The month bar's Today capsule also shows while a day is selected; it goes back to this month and clears the selection.
6. Settings > Dock widgets: "Week numbers" switch, off by default, under "Week starts on".

## Click rules (single source: `Desktop::pick_day`)

- No selection: click a day selects it.
- One day selected: click the same day clears it; click another day makes a range (earlier day first, either order).
- A range: any click starts a new single selection on that day.
- Blank cells (days of the next/previous month, drawn empty) and the weekday header do nothing.
- Browsing months keeps the selection (it is stored as day numbers, so a range can span months).
- Today capsule or the month title: back to this month and no selection. Closing the popup clears both (as `month` today).

## Copy (7 words or fewer, sentence case, no full stop on single labels)

Summary line, `Item::Head` "title\tcaption":
| State | Title | Caption |
|---|---|---|
| Today | `Sun 6 Dec` | `Today` |
| +1 / -1 | `Mon 7 Dec` / `Sat 5 Dec` | `Tomorrow` / `Yesterday` |
| future | `Fri 18 Dec` | `In 12 days` |
| past | `Sat 28 Nov` | `8 days ago` |
| range | `3 Dec to 16 Dec` | `13 days between` (`1 day between`) |

Title weekday/month names: reuse `prayer_tab::DAYS` and `widgets::MONTHS` (first three letters), day then month as the card already writes dates. Add the year only when it is not this year: `Fri 8 Jan 2027`. Range titles drop weekdays. "Days between" is `end - start` (16 Dec minus 3 Dec = 13).

Under it, single selection only, and only for today or later:
- Each waiting reminder that falls on that day: `Item::Pair` "label\ttime", label through `remind::shown`, time through `prayer_os::time_label`. Soonest first (the list is already sorted). At most `remind::MAX` (5).
- None: `Item::Note` `No reminders yet`.
- Button `Item::Widget(WidgetAction::RemindDay)` `Remind me`; when 5 already wait, no button and `Item::Note` `Reminders are full`.
Past day: only the summary line. Range: only the summary line.

## Visual (card.rs `week`, the only drawing change)

- Today marker unchanged (Lamp fill, 26 DIP circle, ink-on-accent digit).
- Selected end day: Lamp ring, stroke 1.75 DIP, same 26 DIP circle (radius 13, centred like today's). If the end day is today, the ring sits 3 DIPs outside the fill (radius 16) so both read.
- Days strictly between the two ends of a range: a capsule band behind the digits, height 26, full cell width, joined across neighbouring cells, rounded (radius 13) only where the run starts and ends in that week row. Colour: the hover tint the card already uses for pressable rows (surface, not accent; never Lamp). The band also runs under the end cells' inner halves so the ring sits on the band's rounded end.
- Week numbers (switch on): a narrow first column, 24 DIPs, Caption size, SECONDARY ink, tabular, centred; the seven day columns share the remaining 228 DIPs (32.6 each; the 26 DIP circle still fits). Header row's first cell stays blank. Number = ISO 8601 week of the row's Thursday (every row has one in both Monday and Sunday starts).
- No new colours; Light theme Lamp is `#9A5200` via the existing `lamp(p)`.

## Items and text

- `Item::CalendarWeek(Option<u8>)` becomes `Item::CalendarWeek(Option<u8>, u8, u8)`: today column, ends mask (bit n = column n has a ring), band mask (bit n = column n under the band). Columns are always 0..6 day columns, week-number column excluded. Header row and the non-card list path pass `(None, 0, 0)`. Update every match (`dock_menu.rs` 219, 980, 1139, 1214, tests 1277/1540/1564/1621; `card.rs` height 50, tests; `graphics/card.rs` 463 and `slide_week`; `graphics.rs` 603/638; `dock_art::calendar_week` ignores the masks).
- Week numbers ride in the text: when on, every week row's text gets one leading field (`"49\t1\t2..."`, header `"\tMo\tTu..."`). `week()` and `slide_week` treat 8 fields as "first is the week number". `dock_art::calendar_week` (non-card) takes the same rule so it stays aligned.
- `Item::Month(bool)` keeps its type; the host passes `browsing || selection.is_some()`, so the Today capsule shows while a day is selected (it already maps to `MonthToday`).
- New `WidgetAction::Day(u8)`: the day of the browsed month clicked (1..31). New `WidgetAction::RemindDay`.
- Reuse `Item::Head`, `Item::Pair`, `Item::Note`, `Item::Widget`. No other new item.

## Hit-testing (`dock_menu.rs`)

- New `fn day_click(rect: Bounds, x: i32, text: &str, dpi: u32) -> Option<WidgetAction>` beside `month_click`: skip a leading 24 DIP week column when `text` has 8 fields, column = `(x - left) * 7 / width`, read that field; a field that parses as `u8` is `Day(n)`; empty or alphabetic (header) is `None`.
- WM_LBUTTONUP: next to the `Item::Month` branch, `if let (Item::CalendarWeek(..), Some(rects)) = (self.items[row], &cards)` returns `day_click(...)` as `Event::Choose(Item::Widget(action))`, else `Event::Consumed`. Remove `CalendarWeek` from the consumed list in that branch.
- WM_MOUSEMOVE keeps `CalendarWeek` out of row hover (no row highlight; the whole row is not one target). No per-cell hover: owner asked for none, and it would need per-cell repaint state.

## State (`host.rs` `Pages`)

- Add next to `month`: `/// The Calendar popup's selected day, or range, as day numbers (\`prayer_tab::day_number\`).` `day: Option<(i64, Option<i64>)>`.
- Cleared where `month` is cleared: `show_widget_popup` (dock_widgets.rs 341) and `MonthToday` (615).
- `Day(n)`: `prayer_tab::day_number((year, month, n))` of the browsed month, then the click rules above. A pure fn `pick_day(selection, clicked) -> Option<(i64, Option<i64>)>` in `dock_widgets.rs` holds the rules so they test without a window.
- Masks per week row in `widget_rows`: the row's first cell's day number is `day_number(year, month, 1) - lead + 7 * week`, so in-month and blank cells both have a number; only in-month cells get bits.
- `MonthBack/Next` slide: unchanged; masks travel with each row's item, so the slide carries them.

## Reminders (reuse; no new store field)

- List: `self.pages.reminders.waiting()` filtered by local day: `(expiry as i64 + 60 * local_now().offset_min as i64).div_euclid(86_400) == day`. shortcut: uses today's UTC offset, so a DST change between now and that day can move a reminder near midnight by an hour; upgrade only if it is seen.
- Opening: `WidgetAction::RemindDay` does what the notch Timer page button does (`notch_clicks.rs` 642-647), with the day: `RemindBox::create(work, days_ahead)` where `days_ahead = day - today`. `days_ahead == 0`: exactly today's box. `> 0`: the static label reads `What time, then what` and the hint `At 9:00 call mum.`; Submit calls `remind::on_day(&line, secs, days_ahead)`; its failure hint is `Try: at 9:00 call mum`.
- `remind::on_day(text, day_secs, days) -> Option<(u64, String)>`: prefix `"at "` unless the first word is `at`, call `parse`, then `delay = p + 86_400 * days - if p >= 86_400 - day_secs { 86_400 } else { 0 }` (turns "today's next 9:00" into "9:00 on that day"). Rejects the `in 20 min` form (it would not be on that day).
- Setting: `set_reminder` unchanged; its notice says "in N h"; for a day ahead it should say the day: when `delay > 86_400`, text `I'll remind you on Fri 18 Dec.` (same date format as the card). `set_reminder` then `refresh_widget_popup(Button::Calendar)` so the new reminder shows at once.
- Owner decision, flag in the report: reminders could only be 24 h ahead; this lets them be set any future day (still 5 at most, still persisted in the store's existing `reminders` lines). The store gains no field; the label is the owner's own typed words, as today; no copied text or notification is saved.

## Settings switch (off by default)

- `src/widgets.rs`: `WidgetPreferences.week_numbers: bool` (`/// The Calendar shows ISO week numbers.`), default `false`.
- `src/settings.rs`: parse `"weeknum" => flag(value).map(|v| self.widgets.week_numbers = v).is_some()` (by line 450); serialize `weeknum={}` in the line at 532-535; test fixture at 1301.
- `src/backup.rs`: add `"weeknum"` after `"weeksun"` (line 60).
- `src/settings_window.rs`: `const WEEKNO: usize = 216;` (free), `WEEKNO => &mut s.widgets.week_numbers` beside `PILLLOW` (567).
- `src/settings_window/routes.rs`: `r(WEEKNO, C, "Week numbers", "")` right after the `WEEK1` row (424); add `WEEKNO` after `WEEK1` in the group list (827).
- Host: `widget_rows` reads `self.settings.widgets.week_numbers` like `week_sunday`; an open Calendar card picks it up on its next refresh (same as week start today).

## Card height

Base (unchanged): bar 44 + header and six weeks 7 x 32.
Added only while a day is selected (`card::layout` already sizes from the items; `update_rows` relists when the item count changes):
- Past day, or range: Head 30.
- Today or later, no reminders: Head 30 + Note 26 + button 44 = 100.
- With k reminders: 30 + 32k + 44, at most 234 at 5.
Week numbers: no height change. The height change is instant (relist), as when Water's Remove row appears; no new tween.

## Tests to write

- `dock_menu.rs`: `day_click` maps a column to `Day(n)`, a blank cell and the header to `None`, and skips the week column when the text has 8 fields.
- `dock_widgets.rs`: `pick_day` click rules (select, toggle off, range either order, third click restarts).
- `dock_widgets.rs`: masks for a range crossing a week and a month boundary (bits only on in-month cells), and for today selected.
- Summary caption: Today / Tomorrow / Yesterday / In 12 days / 8 days ago / 13 days between / 1 day between.
- `remind.rs`: `on_day` for a later time today's clock, an earlier clock, `9pm`, a missing `at`, and rejection of `in 20 min`.
- Reminder day filter: an expiry at 23:59 local stays on its day; 00:01 goes to the next.
- `widgets.rs`: ISO week of the row's Thursday (1 Jan 2026 is week 1; 28 Dec 2026 is week 53; 1 Jan 2027 is week 53).
- `settings.rs`: `weeknum` round-trips and defaults off; backup key list includes it.
- Existing card/calendar tests updated for the new `CalendarWeek` shape.

## Not done (asked for nothing more)

No per-cell hover, no reminder cancel from the calendar (the notch Timer page has it), no reminder editing, no new window.
