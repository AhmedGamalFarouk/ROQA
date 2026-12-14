# Asr time (Standard or Hanafi)

Settings row for owner decision 1 in `reports/modules/09-prayer-practice.md`. Stills in `asr-choice/`: `01-classic.png` (Classic, Standard), `02-light.png` (Light, Hanafi), `03-list-and-search.png` (open list and search, Classic). Source `asr-choice/mock_stills.py` (Pillow stand-ins that reuse the muslim-features helpers). In the stills, the Lamp dot and tint only mark the new row. The real row has neither.

## Place
- Settings > Prayer > card "Reminders", **directly under "Prayer method"**, above "Hijri date". The method and the Asr rule together decide the times, so they sit next to each other.
- Card order after the change: Prayer reminders, Prayer method, **Asr time**, Hijri date, Heads-up before the prayer, Pause media at prayer time.
- `routes.rs`: one `r(..)` entry in that card. Add its id to the Prayer list in `pages_of` (after `PMETHOD`). Ids and the show/choose code go in `settings_window/muslim.rs` with the other Muslim combos (id 350 is free). The `rows`/`show`/`choose` dispatch is grouped by range, so wire the new id into it the same way `DHIKRRAND` is wired.

## Control
- The existing drop-down, `Kind::Combo(170)`: the same control and width as "Hijri date" right below it, so the two controls line up. No new control, no segmented switch.
- Rows, in this order: **Standard**, **Hanafi**. Default **Standard**, stored as a plain bool (`Params.hanafi`); a missing key reads as Standard.
- Spacing: a two-line row, 56 high, control 32 centred (`spacing-system.md`). Nothing else on the page moves except that every row below it shifts down by one row.
- Ink: like every other combo. Lamp never appears on this row.

## Copy (brand voice, sentence case, no em dashes)
| part | text | words |
|---|---|---|
| Row title | Asr time | 2 |
| Caption | Hanafi starts Asr later. | 4 |
| List rows | Standard / Hanafi | 1 each |

- The caption is the short note on what Hanafi changes. It goes in the row's own caption line, the same place "Hijri date" says "Moon sighting differs by country." No extra note row and no second caption. The caption stays the same whichever row is picked.
- "Standard" is the row name (it covers the Shafi'i, Maliki and Hanbali rule). Do not name schools in the list: one plain word beside "Hanafi" reads fastest.

## Updates take effect at once
- No hint and no "Saved" text. Every Settings row already takes effect as soon as it is picked; this row does too: Asr moves on the Prayer page, the dock Prayer tile and card, and the next Asr reminder and heads-up are scheduled again. Adding a hint here alone would suggest the other rows wait.
- Not in this slice: showing today's Asr time in the caption ("Today 15:24"). That belongs to proposal 5 (shift rows show the result) and should be done for all rows at once if the owner takes it.

## Search
- The row title "Asr time" is indexed automatically (location Prayer > Reminders).
- Add one alias line in `search.rs` (`aliases` match by id): `"hanafi shafi madhab school juristic"`. Then "hanafi" or "madhab" finds only this row. "asr" also finds "Asr shift" and the Sound list's Asr, ranked below it because the title matches first (`03`).

## Done when (design side)
- The row sits between Prayer method and Hijri date in Classic and Light, matching `01`/`02`. The combo is 170 wide, right-aligned with Hijri date, and the row is 56 high.
- Copy matches the table exactly; the list has two rows; Standard is preselected on a fresh store.
- Searching "hanafi" lands on the row.
