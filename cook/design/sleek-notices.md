# Sleek notices: one pill for every notice

## Decision

The owner's reference (another app's water reminder) is a slim dark capsule: round icon disc, bold title, muted one-line subtitle, two pill buttons at the right. ROQA takes the idea, not the look: every notice that today opens the whole panel or draws a heavy row becomes the **sleek notice pill**, the compact notice row of `notice-redesign.md` with a new inside. The closed glance (clock) stays above the row; the notice never opens the panel. Brand rules hold: capsule grammar, Lamp only on the one primary action, ink-over-body tones, three motion curves, voice of 7 words or fewer.

What changes from today's compact row: no inner raised plate (the notch body is the card), a 30-DIP icon disc, a 13/600 title with a 12/400 secondary subtitle, buttons that are 28-DIP capsules sized to their labels, and up to two buttons (one quiet, one accent). Kinds that still open the panel today (plain notices, prayer, water, timer, battery, volume, Eject, Progress) move onto the pill. Only the permission question (Ask) stays in the open panel, restyled.

Mock stills, 440 x 104 at 96 DPI, synthetic copy, default clock (static design, not native capture):

| | Classic | Light |
| --- | --- | --- |
| Water, two buttons | [classic-water](sleek-notices/classic-water.png) | [light-water](sleek-notices/light-water.png) |
| Reminder, two buttons | [classic-reminder](sleek-notices/classic-reminder.png) | [light-reminder](sleek-notices/light-reminder.png) |
| Plain notice, title and subtitle | [classic-info](sleek-notices/classic-info.png) | [light-info](sleek-notices/light-info.png) |
| Drive, one accent button | [classic-eject](sleek-notices/classic-eject.png) | [light-eject](sleek-notices/light-eject.png) |

The mocks' glyphs are stand-ins; the build draws the existing `glyphs.rs` paths.

## Pill anatomy (DIP at default notch size, from the grown body's left edge and the monitor top)

| Part | Spec |
| --- | --- |
| Body | Grows from the rest pill in the same HWND, as today (`grow_glance`). Height 74, bottom radius 37 (h/2), 10-DIP concave top flares, existing shadow. Width 320 with no or one button, 360 with two (the open panel's width). Clamped to the client width; copy trims before buttons do. |
| Glance band | Top 28 DIP: the existing glance (clock) centred at y=14, unchanged. Its hit shape is still the only way to open the panel. |
| Row | `(10, 28, width - 20, 40)`. **No fill** in the compact pill: the body is the surface. Paint and hit regions clip to the body outline, as today. |
| Icon disc | 30 x 30 circle at row `(6, 5)`. Fill ink at `HOVER` (0.12) over the body. Glyph 16 DIP optical size, centred, existing `glyphs::draw`, ink at `STRONG`, never accent. A kind with no mark has no disc; its text starts at row x=16. |
| Text column | Starts at row x=46 (disc + 10). Ends 8 DIP before the leftmost button, or 12 DIP before the row's right end. Leading-aligned, Segoe UI Variable, tabular numerals. |
| Title | 13/600, ink 1.0, one line, end-ellipsized. With a subtitle its line box is row y 4..20; alone it is vertically centred. |
| Subtitle | 12/400, ink at `SECONDARY` (0.62), one line, end-ellipsized, line box row y 20..36. Ellipsize the subtitle before the title. |
| Wrapped body | A Bell line with no title split keeps today's `bell_text`: 13/400, up to two lines, 14-DIP step, centred as a block. |
| Buttons | Capsules 28 high, radius 14, vertically centred in the row, 6 DIP right inset, 6 DIP apart. Label 12/600, centred. Fixed widths so layout needs no text measure: primary 64, quiet 72 (fit "Drank", "Done", "Eject"; "Snooze", "Later"). The drawn capsule is the hit region. |
| Primary button | Rightmost. Fill `p.accent`, label `p.ink_on_accent()`. At most one per pill, and only when the kind has a real primary action. |
| Quiet button | Left of the primary. Fill ink at `SELECTED` (0.18), label ink 1.0. |
| Progress | A kind with progress draws its bar in the subtitle slot: 4 high, capsule, track ink at `SELECTED`, fill `p.accent` (the one progress fill). |

Open panel (the user opened the notch while a notice shows): the existing footer keeps its place below the page (`plate_top`) with the same inside. The plate stays (it sits under page content): 44 high (was 36), radius 22 (capsule), fill ink at `RAISED`, 24-DIP side insets, disc 28, same title, subtitle and button sizes, 8-DIP inner padding. If the page already shows a filled accent primary (playing Media, running Timer), the notice's primary turns quiet, as today.

### Theme colours (tokens only, no new palette)

All five themes use `Palette` as is: body `p.body`, ink `p.ink` with `p.ink_alpha(..)` over the ladder (`HOVER`, `SELECTED`, `SECONDARY`, `STRONG`), accent `p.accent` with `p.ink_on_accent()`. Frosted tint and Liquid glass get the same alphas over their material, so the disc and quiet buttons stay fill-separated, never outlined. Settled contrast: subtitle 0.62 is about 7.6:1 on Classic and about 5:1 on Light (`#ECEEF2`); accent labels 10.3:1 (Classic) and 5:1+ (Light, white on `#9A5200`). Keep every settled text at 4.5:1 or above; match_accent may recolour only the primary fill.

### Copy split (one rule, in `graphics/notice_footer.rs`)

The row's text stays one `String` in `Power`. The painter splits it into title and subtitle:
1. At the first `'\n'` when present (producers that want an exact split write `"Title\nSubtitle"`).
2. Bell only: at the first `": "` when the head is at most 24 characters ("Mail: Alice, lunch at noon?" gives "Mail" over "Alice, lunch at noon?").
3. Otherwise at the first `". "` ("Couldn't read settings. Changes won't save.").
4. Otherwise the whole line is the title; a long Bell line with no split uses the wrapped body.

A trailing `.` is dropped from both parts when drawn (the stored text is unchanged, so `downloads::target` and other text matches keep working). Unit-test the split as a pure function.

## Motion and input

Unchanged from `notice-redesign.md`: the 5-DIP rise and fade over the existing notice tween, growth driven by that tween, 240 ms `slide`, in-app fast mode x0.6, open/close springs. Buttons have no press animation of their own; hover shows ink at `HOVER` over a quiet button only, painted on the existing hover repaint, no new timer. Every button acts only on a press and release on the same drawn capsule of the same shown notice (`painted_identity`, capture kept between), after the existing 500 ms settle guard. A click on the row outside the buttons dismisses a row kind (`Extra::row()`), as today; on a kind with buttons the row is inert. Queue, promotion, holds, sounds, full-screen policy and expiry are unchanged except where the table says so.

## Notice kinds mapped to the pill

`Mark` is a new tiny `Copy` enum in `power.rs` naming the disc glyph; `graphics/notice_footer.rs` maps it to an existing `Glyph`. No new glyph is drawn.

| Notice (producer) | Extra after | Mark (glyph) | Title | Subtitle | Buttons (quiet, primary) |
| --- | --- | --- | --- | --- | --- |
| Windows notification (`notification_peek`, `toast.rs`) | Bell | Bell | App name | Title, text | none; row click dismisses |
| Script `roqa.exe notify` | Bell | Bell | Line (or wrapped body) | none | none |
| Agent state (`agent_reports`) | Bell | Bell | "Codex needs you" | none | none |
| Download saved (`show_saved`) | Bell | Bell | "report.pdf saved" | none | none; row click opens, as today |
| Due reminder (`refresh_reminders`) | Snooze | Clock | Label, or "Reminder" | "Reminder" when labelled | Snooze (10 min), **Done** |
| Reminder list full on Snooze | Snooze | Clock | "Reminder" | "8 reminders are already waiting" | Snooze, **Done** |
| Snoozed (`snooze`) | Snoozed | Clock | "Snoozed for 10 min" | none | none |
| Reminder set (`set_reminder`) | Peek | Clock | "I'll remind you in 25 min" | none | none |
| Water due (`refresh_water`) | **Water** (new) | Glass | "Time for water" | `water::text` | Later, **Drank** |
| Water logged (Drank) | Peek | Glass | "One more glass" | `water::text` after | none |
| Prayer due (`fire_prayer`) | Peek | Prayer | "Time for Asr" / "Asr in 10 min" | none | none; still shows over a full-screen app |
| Timer, Pomodoro status (`host.rs` timer done, cancel) | Peek | Timer | "Focus done" | "Break started" (second sentence) | none |
| Battery (`Power::update`) | Peek | Charging / Battery | "Charging 80%", "Battery low 15%" | none | none; mascot wince unchanged |
| Volume from outside ROQA (`host.rs`, VOLUME_NOTICE) | Peek | Speaker / Muted | "Volume 40%", "Muted" | none | none |
| Drive arrived with Eject (`drive_identified`) | Eject | Drive | "Drive E: connected" | none | **Eject** |
| Drive arrived, no Eject; Ejecting; eject result | Peek | Drive | existing copy | none | none |
| Camera, speaker, headset (`show_device`, `show_headphones`) | Peek | Speaker (camera: none) | existing copy | none | none |
| Caps Lock, layout, mic (`key_pill`, `toggle_mic`) | Peek | Keys (mic: none) | "Caps Lock on", "Mic muted" | none | none |
| Rain soon (`rain_soon`) | Peek | Rain | existing copy | none | none |
| Script progress (`show_progress`) | Progress | none | "Build 40%" / "Build done" | accent bar | none |
| Plain notices (`show_notice`: open failed, still reading, dock full, Shelf, sleep refused, settings unreadable, greeting, screen text) | Peek | Info | first sentence | second sentence | none |
| Ask (agent permission, `show_ask`) | Ask, **stays in the open panel** | none | command, two lines, 10.5/400 as today | none | Allow (quiet), **Deny** (accent, rightmost), restyled to 28-high capsules |

Ask stays in the panel because the whole command must be visible before Allow can be pressed (`ask_fits_at`); the pill's text column is too narrow for that. "Removed from Shelf. Select Undo to restore." keeps its copy; an Undo button on the pill is a possible follow-up, not in this spec.

## Implement slices (each passes `scripts\verify.ps1` alone, in order)

Read `.agents/skills/rust-best-practices/SKILL.md`. Reuse `NoticeFooter`, `glyphs::draw`, `draw_text`, `rounded`, `with_alpha`, the footer press path in `host/notch_clicks.rs`, and `Power`'s queue. No new window, timer, setting, thread or disk write. Report the exe byte delta per slice.

**1. Pill anatomy for today's footer kinds.**
`src/layout/notice_footer.rs`: compact row 40 high at y 28, body grows to 74 high / radius 37 (`grow_glance`: height +44, radius +22), width 320 or 360 by button count (`COMPACT_WIDTH` becomes a function of the kind's button count); open `PLATE_HEIGHT` 44, radius h/2 (`plate_radius`). `NoticeFooter` gets `quiet: Option<Bounds>` beside `button` (primary, fixed 64; quiet 72, 6 apart); `hit` takes a part (row, primary, quiet). `src/graphics/notice_footer.rs::draw`: no plate fill when `compact`; disc, title/subtitle split (pure fn + test), buttons per this spec; Snooze row draws Snooze (quiet) and Done (primary). `src/host/notch_clicks.rs` footer press path: Snooze on quiet, Done on primary (clears like a row dismiss). Done when: existing footer tests updated (`compact_snooze_uses_the_drawn_capsule...` covers both capsules at 96/120/144 DPI), split test passes, Bell/Peek/Snoozed draw with the new inside, a second-monitor live check shows a reminder and a notification.

**2. Marks on the disc.**
`src/power.rs`: `pub enum Mark { None, Bell, Clock, Glass, Prayer, Timer, Battery, Charging, Speaker, Muted, Drive, Keys, Rain, Info }`; `Extra::Peek` becomes `Extra::Peek(Mark)` (update `footer`, `row`, `plain`). Producers in `src/host/notices.rs` (`show_device`, `show_headphones`, `rain_soon`, `key_pill`, `toggle_mic`, `pill`) pass their mark; `graphics/notice_footer.rs` maps `Mark` to `Glyph` and skips the disc for `Mark::None`. Done when: every Peek in the table shows its glyph, `power.rs` tests compile with `Peek(Mark::None)` where they used `Peek`.

**3. Plain notices move to the pill.**
`src/host/notices.rs::show_notice` announces `Extra::Peek(Mark::Info)` and presents through `present_notice`, never `open_notches`. Callers with a better mark pass it through `show_notice_with` (timer and Pomodoro in `host.rs`, `set_reminder`, eject results in `host.rs` and `press_notice_button`, battery in `Power::update`, volume in `host.rs`, screen text). `fire_prayer` announces `Peek(Mark::Prayer)` and keeps the full-screen overlay half of `reveal_notice` (paint, `set_visible`, `overlay = true`) before `present_notice`; `announce_prayer`'s queue rule is unchanged. Done when: no producer except Ask opens the panel for a notice, prayer still shows over a full-screen app (live check on the second monitor), the queue tests in `power.rs` and `shots.rs` pass unchanged in meaning, low battery still makes the mascot wince.

**4. Water reminder with Drank.**
`src/power.rs`: `Extra::Water` (footer, guarded like Snooze, not `row`). `src/host/notices.rs::refresh_water` announces "Time for water\n" + `water::text` with `Extra::Water` and `PRAYER_NOTICE` hold, chime as today. Footer press path: Drank calls `water_drink`, `sync_water`, then a `Peek(Mark::Glass)` "One more glass\n" + new `water::text`; Later clears like Done. Done when: one Drank press adds exactly one glass (unit test on the press path or `water_drink`), a stale press after the notice changed does nothing, Later dismisses, the next slot is still scheduled from the clock.

**5. Eject and Progress on the pill; Ask restyled.**
`Extra::Eject` and `Extra::Progress` join `Extra::footer()`; Eject is the primary capsule through the footer press path (move its branch out of `notice_button_at` / `press_notice_button`, keep the identity check against `arrival`); Progress draws the bar in the subtitle slot. `drive_identified` and `show_progress` present through `present_notice`. Ask keeps `notice_text` in `src/graphics.rs` but its buttons become 64 x 28 capsules with 12/600 labels (`layout::notice_button` widths and step), and `graphics/ask.rs::ask_fits_at` keeps measuring the real column. Done when: `a_wide_command_is_not_shown_whole` and the ask button tests pass with the new widths, Eject still ejects by identity and a removed drive retires it, `notice_text` no longer has an Eject or Progress branch.

## Open for the owner

- Reminder gets a second button, Done (accent), and Snooze turns quiet; today Snooze is the only, accent, button.
- Water gets Later and Drank; Drank logs a glass from the notch.
- Ask stays in the open panel (safety: the whole command must show).
