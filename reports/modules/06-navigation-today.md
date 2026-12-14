# 06. Navigation and Today | Open the notch, know what's next

## 1. Verdict

ROQA already has the audit's "Home": with nothing playing, the Media page shows the clock, both dates, the eyes and one clickable "next thing" line (timer, then prayer, then weather). Its header still reads "Media", the rail still lights a music note, and nothing says the line can be clicked.
The change that matters most is to **name that state honestly** (header and rail glyph follow the state, copy only) and make the next-thing line include reminders. Then decide whether the Today page earns its slot: most of what it shows is already on the idle page or in dock popups.

## 2. Audit claims checked

Static read of `762c4c5` plus uncommitted edits in the shared checkout (another thread is editing `widgets.rs` for the calendar date modes). No build, no live run. Stills: `cook/stills/r931/10-media-rest.png`, `10-widgets-rest.png`, `13-rail-hover.png`.

| Claim | Finding | Evidence |
|---|---|---|
| Idle Media's heading says Media but shows clock, date, eyes and next prayer | VERIFIED. Header is the literal "Media". The line under the eyes is `tabs::glance`: a running timer first, then next prayer, then weather; "Nothing playing." when none. | `src/graphics/media.rs:124-128`, `src/tabs.rs:208-234`, still `10-media-rest.png` |
| (Not in audit) The glance line is already a route | VERIFIED. A click opens the tab it speaks for; hover draws a wash. No other affordance. | `src/host/notch_clicks.rs:684-700`, `src/graphics/media.rs:170` |
| Today shows water, date and computer meters | VERIFIED. Three tiles: Water with `+1`, date (day number, weekday, Hijri month), CPU/Memory/Disk. | `src/graphics/tab_art.rs:536` (`today_page`), still `10-widgets-rest.png` |
| Give every Today tile a route to full controls | ABSENT, VERIFIED. Only `+1` is clickable. The date and System tiles do nothing; the full controls exist only as dock popups (Water, Calendar, System). | `src/host/notch_clicks.rs:604-607` |
| The small icon rail demands recognition | PARTLY WRONG. The rail expands on hover into a capsule with glyph and name. Recognition is still needed before hover, and there is no keyboard focus on the notch at all. | `src/graphics/tab_art.rs:200-230`, still `13-rail-hover.png`; no `WM_KEYDOWN` in `src/host*.rs` |
| Reordering helps experienced users more than newcomers | VERIFIED as a fact of placement: reorder lives only in Settings (Sohrus page). The wheel over the open notch flips pages. | `src/settings_window/sohrus.rs:314`, `src/host.rs:2178` (`flip_tab`) |
| Don't change a page someone is using | VERIFIED. During one open, the user's pick wins over a song starting. On the next open, a live song wins, else the last used page. The pick clears once every notch has closed. | `src/tabs.rs:157-164` (`pick`), `src/host.rs:4227-4237` |
| Show the page name on focus | PARTLY. Name on hover (above). Focus does not exist; keyboard on the notch is a new capability, not a tweak. | as above |
| (Not in audit) Today costs work only while shown | VERIFIED. System meters are sampled on a worker every 1 s only while Today is open (or the System popup shows). Fine for priority 1. | `src/host/dock_widgets.rs:60-64`, `src/widgets.rs:85` |
| (Not in audit) Today is on by default | VERIFIED. All tabs on except Limits and Dhikr. | `src/tabs.rs:86` |
| (Not in audit) Stale doc comment | VERIFIED, trivial. `select_tab` still says "or UI Automation", which the hard rule removed. | `src/host.rs:2201-2202` |

## 3. Market notes

- **NotchNook (macOS)**: the open notch is a "Nook" home (media plus chosen widgets) and a separate "Tray" for files; widgets are swapped in settings ([Digital Trends](https://digitaltrends.com/computing/macbook-notch-redeemed), [SourceForge listing](https://sourceforge.net/app/notchnook/mac/)). Lesson: media and glance share one home; ROQA already does this, it just labels it "Media".
- **Apple Live Activities / Dynamic Island** ([HIG](https://developer.apple.com/design/human-interface-guidelines/live-activities), [ActivityKit](https://developer.apple.com/documentation/activitykit/displaying-live-data-with-live-activities)): one ongoing thing gets the compact slot; the system chooses which. Lesson: a single ranked "next thing" line is the proven shape. ROQA's ranking (`glance`) is explicit and testable, which Apple's is not.
- **iPhone StandBy** ([Apple guide](https://support.apple.com/guide/iPhone/iph878d77632/ios), [MacRumors](https://www.macrumors.com/how-to/use-standby-mode-iphone/)): idle screen is clock first, widgets second, live activity takes over. Same order as ROQA's idle page.
- **Windows Widgets** ([Microsoft](https://support.microsoft.com/windows/stay-up-to-date-with-widgets-7ba79aaa-dac6-4687-b460-ad16a06be6e4)): a separate board of cards plus weather on the taskbar. Lesson: a whole board of tiles is what Windows already offers; ROQA's difference is one calm line, not a second widget board. That argues against growing Today.

## 4. Ranked proposals

No proposal adds a thread, timer or polling. All read views the host already holds.

**1. Name the idle state honestly. H / S / UI (copy + glyph) / ~+100 B.**
- When no track is live, the header stops saying "Media" (recommended: "Now"; designer decides, and must not collide with the "Today" tab name). The rail cell for that slot shows a non-music glyph while idle. Playing keeps "Media" and the note.
- Touches: `src/graphics/media.rs:124-128` (title string from state), `src/graphics/tab_art.rs` rail glyph pick (`Glyph::tab`), `src/graphics/glyphs.rs:207` area. `Tab::name()` stays "Media" for Settings so stored keys and settings rows do not change.
- Perf: none (same draw, different string). Risk: rail and header must agree in the same frame; both read the same `live` flag.

**2. The next-thing line includes the next reminder. H / S / non-UI (copy) / ~+200 B.**
- Order: running timer, then a reminder due within the hour ("Reminder at 4:30", no label text, so nothing private shows on a shared screen), then prayer, then weather. Click opens Timer, where reminders live. During a Focus phase say "Focus, 12 min left" (the timer view already has `label`).
- Touches: `src/tabs.rs::glance` (one new `Option<u64>` argument), its caller at `src/host/notch_clicks.rs:692` and the draw caller, plus a case in `the_glance_says_the_next_thing_from_a_tab_that_is_on`.
- Perf: reads `reminders.waiting()`, a short slice. Risk: the reminder time must use the same local clock as `remind.rs` (wall seconds).

**3. Show that the line is a route. M / S / UI / ~+100 B.**
- A small chevron or the target tab's glyph at the end of the glance capsule at rest, not only the hover wash. Designer decides which; ink, not accent.
- Touches: `src/graphics/media.rs` (glance capsule, ~L170), `layout::glance_at` hit width if the capsule grows.

**4. Decide Today's place. M / S / non-UI (default flip) / ~0 B.**
- The idle page already carries clock, both dates and the next thing. Today adds only Water `+1` and the meters, both also on the dock (Water tile and popup, System popup) and, with Sohrus's readings, on the closed pill. Recommend: Today **off by default for new stores** (`Tab::DEFAULT[6] = false`), kept in Settings. Existing users keep their switch. Do not delete the page until a live comparison says so (audit's own Check).
- Touches: `src/tabs.rs:86` and its tests; `README.md` features line if it says Today is on by default (same commit, per AGENTS.md).

**5. Today tiles route somewhere. L / M-L / UI / ~+1-2 KiB.**
- Date tile opens the Calendar, System tile opens the System view. Those are dock popups whose `dock_menu::Spec` requires a dock owner (AGENTS.md anchored rule). Opening them from the notch means either a new notch-owned path (risk: the anchored-ownership audit) or opening the dock's popup on the nearest dock (odd if the dock is tucked or off on that monitor). Only if P4 keeps Today on by default.
- Touches: `src/host/notch_clicks.rs`, `src/host/menus.rs` (`open_popup`), `src/anchored*`. Needs regression tests for ownership.

**6. Keyboard focus on the notch rail. L / L / UI / +2-4 KiB.**
- Arrow keys across pages, name shown on focus, Escape closes. Needs the notch to take focus, which changes how it coexists with the foreground app. Not UIA, so no hard rule reopened, but large. Later, with module 02's keyboard work.

**Cut:** a separate labeled page picker on open (the hover-expanded rail already labels; a second picker adds a step for repeat users). A Pause button inside the glance (the line navigates in one click to the page that has Pause; a second control on the idle page adds a mis-click target). Making the mascot smaller to fit more (the brand's companion; it displaces no action today).

## 5. First slice

Proposals 1 and 2 together (one copy-level change to the idle page).
- Done when: (a) with nothing playing, the header no longer says "Media" and the rail's first cell shows the idle glyph; with a live track both read Media and the note. (b) `glance` returns the reminder line when one is due within 60 min and no timer runs, before prayer; a unit test covers timer > reminder > prayer > weather and "reminder 61 min away is skipped". (c) The reminder line shows no label text. (d) Settings still lists the tab as "Media"; stored `tabmedia` key unchanged. (e) `scripts\verify.ps1` passes; report exe byte delta. (f) Capture `10-media-rest` and `13-rail-hover` on the second monitor and compare with r931.

## 6. Design handoff

- **P1 + P3 idle page naming** → `cook/design/notch-idle-name.md`, stills: idle rest, idle rail hover, playing rest. Designer decides: the idle header word (≤7 words, sentence case; avoid "Today" and "Home" if it reads as a separate destination), the idle rail glyph (20 px grid, stroke 1.75, from the existing outline set if one fits: clock or eyes), and the glance affordance (chevron vs target glyph; ink, never Lamp, which is not on the accent list for this). Spacing follows `cook/design/spacing-system.md`; do not re-spec.
- **P2** copy only: one-line addendum to `cook/design/lumabar-redesign.md` with "Reminder at 4:30" and "Focus, 12 min left" (tabular numerals).
- **P5** only if approved: `cook/design/today-routes.md` with where each tile lands and the pressed state.

## 7. Owner decisions

1. When nothing plays, should the notch stop calling its first page "Media"? **Recommend yes**; the designer picks the word.
2. Should the next-thing line include your next reminder (time only, no text)? **Recommend yes.**
3. Should Today be off by default for new installs (you keep yours)? **Recommend yes**; its date is already on the first page and water and meters are on the dock.
4. Should Today's date and System tiles open the dock's Calendar and System views? **Recommend no for now**, unless you keep Today on by default; it touches the popup ownership rules.
5. Keyboard navigation in the notch: later, with the desktop-safety keyboard work? **Recommend later.**

## 8. Decision log

- plan-ceo-review: the audit's top idea ("test Home instead of idle Media") already exists in code as the glance line. Reframed it as naming plus one more source, not a new page. Took "reduce scope" on the labeled picker (cut) and on the Pause-in-glance idea (cut).
- plan-ceo-review: challenged Today's existence as the audit asked. Chose "off by default for new stores" over deletion: reversible, no data loss, and the audit's own Check asks for a comparison first.
- plan-eng-review: P1 keeps `Tab::name()` and store keys unchanged so Settings, backups and `normalize_order` are untouched. P2 extends a pure function with a test; no host growth (`host.rs` ceiling untouched). P5 flagged as touching the anchored-owner invariant; deferred.
- plan-eng-review (rust-best-practices): P2 passes `Option<u64>` (next due wall time) instead of borrowing the reminder list, keeping `glance` pure and the test simple.
- plan-design-review: no new accent use; reminder line hides label text for privacy (module 05's sharing concern). Spacing excluded per brief.
- No proposal reopens an AGENTS.md hard rule. Keyboard focus (P6) is not UIA/Narrator, so it does not reopen that rule.
- Did not run ROQA, builds or captures (brief). Uncommitted `widgets.rs`/`tabs.rs` edits belong to another thread; claims above hold for both the committed and working copy.

## Owner answers (owner asleep, Chief auto-accepted 2026-12-14)
1 yes, rename idle header (designer picks word and icon). 2 yes, reminder time only. 3 keep Today default unchanged. 4 no. 5 later. Design: cook/design/idle-page.md, then build.
