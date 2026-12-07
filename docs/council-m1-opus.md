# Council M1 (Opus 5.5): Settings window UX and IA

Scope: `src/settings_window.rs`, `src/settings_window/*`, `src/host/settings_bridge.rs`, against
`cook/design/settings-redesign.md`, `settings-displays-map.md`, `settings-search.md`, BRAND, RUBRIC and AGENTS.md hard rules.
Evidence: code read by span; stills `cook/stills/r21/20-settings-general.png`, `22-settings-scrolled.png`. No live run.

## Score: 7.4 / 10

Strong: steady frame (rail, pinned heading, fixed footer, Close is not Cancel), apply-as-you-go with specific refusals,
short local tabs, displays map, one capsule grammar, one Lamp action per page, neutral ink focus ring.
Weak: search fails on the agent hook rows, two names for the notch tabs, related controls split across routes,
a permanent guide card above the fold on the busiest page, single-row groups, and copy over the 7-word voice rule.

## Findings, most severe first

1. **Search cannot find an agent hook by name; "hook" gives 8 identical results.** `src/settings_window/search.rs:282`
   indexes a Btn row by `row.title` (the button text, "Add hook"); the agent name is in `row.caption`, which search skips
   (`routes.rs:631-647`). Searching "cursor" or "codex hook" shows "No settings found." or ends on the Limits row.
   Searching "hook" lists eight "Add hook" rows; the group is added to tell them apart, but all share "Hooks", so the
   paths are identical too (`search.rs:296-305`).
   *Fix:* in `matches`, for `AGENT_BTN..=AGENT_BTN + 6` and `ASK_BTN`, use label `format!("{} hook", row.caption)`.
   Add one test to `search.rs` tests: "cursor" returns `Target::Setting(AGENT_BTN + 4)`.
2. **Two names for one thing: "Tabs" vs "Page order".** Notch › Tabs and tiles has a "Tabs" group, then "Page order"
   with "Page to move", "Toward the first page", "No pages on." (`routes.rs:419-434`, `sohrus.rs:305`, `sohrus.rs:322`).
   This breaks Nielsen #4 (consistency) because the same notch tabs get a second name.
   *Fix:* rename to "Tab order", "Tab to move", "Toward the first tab", "Toward the last tab" and "No tabs on." Update the
   `search.rs` aliases or tests if they assert the old words.
3. **Auto-hide is split across three routes.** "Hide behind windows" is on Dock and on Notch, but its Reveal and Hide
   delays are on Appearance › Edge timing (`routes.rs:189-205`). That is not where users look (Krug); these settings
   are behaviour, not looks.
   *Fix:* move the Edge timing card to General, after Behaviour (General's caption is "Where ROQA shows up."). Appearance keeps
   Theme and Motion.
4. **The guide card sits first on General forever.** "Get started / Show guide" (`routes.rs:107-121`) is above Show ROQA
   on every visit, while the guide itself only auto-starts on first run (`settings_bridge.rs:95-99`). In r21/20 it pushes
   Behaviour to the fold.
   *Fix:* make Get started the last General card. Change step 0 to "Use Displays above." (`sohrus.rs:248`) and
   `DISPLAYS_CARD` from 2 to 1 (`settings_window.rs:80`). `start_guide` already scrolls to it (`reveal_extra_top`, `sohrus.rs:201`).
5. **Single-row groups add headings that group nothing.** "Volume and brightness" (2 rows) is split from "Dock buttons"
   (`routes.rs:272-278`). Limits has "Dock" (1 row) and "Display" (1 row) (`routes.rs:583-604`). Hotkeys has a heading
   "Why Ctrl and Alt" for one note (`routes.rs:664-672`).
   *Fix:* fold the volume and brightness rows into Dock buttons. Merge Limits' Dock and Display into one card "Dock".
   Move the Hotkeys note into Shortcuts as its last Note row and drop the card. Keep Prayer › Dock, which matches the
   per-feature dock pattern.
6. **Copy over the brand's 7-word voice limit** (BRAND voice; the footer and captions are UI voice). Replacements:
   | Where | Now | New |
   |---|---|---|
   | `settings_window.rs:2109` | A shift is whole minutes from -30 to 30; the nearest is kept. | Use whole minutes, -30 to 30. |
   | `settings_window.rs:1717` | Enter minutes, m:ss or h:mm:ss, from 1 second to 24 hours. | Use 1 second to 24 hours. |
   | `settings_bridge.rs:212`, `:225` | Switch the Timer tab on to … | Turn on the Timer tab first. |
   | `settings_window.rs:777`, `:818` | Added. Trust it once in Codex with /hooks. | Added. Trust it in Codex: /hooks. |
   | routes FSHIDE | Hide the dock and notch over a full-screen app | Over a full-screen app |
   | routes RSOUNDS | Master switch for the timer and prayer sounds | Timer and prayer sounds |
   | routes MATCH_ACCENT | Tint progress bars and active tabs with the system accent | Tints progress and active tabs |
   | routes DOCK_HIDE / NOTCH_HIDE | Rest the pointer at the bottom/top edge to bring it back | The bottom/top edge brings it back |
   | routes PPAUSE | Pauses a playing player (Media tab on), never resumes | Needs the Media tab. Never resumes. |
   | routes AGENT_ON | The eyes and pill show a coding agent working | Eyes show a coding agent working |
   | routes ASK_BTN caption (left label) | Allow or deny Claude's questions in the notch | Claude Code questions |
   | routes PRAYER | Worked out on this PC. Uses the Weather location. | Worked out here from your Weather location. |
   | routes DETECT | Shares your location with Open-Meteo. Hourly at most. | Sent to Open-Meteo, hourly at most. |
   | routes CITY | Looked up once on Open-Meteo. Leave empty for no weather. | Looked up on Open-Meteo. Empty means none. |
   | routes About › Online | Only Weather and Limits go online. The rest stays on this PC. | Only Weather and Limits go online. |
   | routes LABEL (Hotkeys) | Windows keeps Win+number, so these use Ctrl+Alt. | Win+number belongs to Windows. |
   Keep the Add-hook review dialog body and its file list as they are: it is a safety review, and the rule never cuts what files it touches.
7. **Nit:** the doc comment on `draw.rs:212` says "an accent ring while focused", but `keyboard.rs:39-41` draws an ink ring,
   which is correct for the brand. Fix the comment.

Checked and fine: footer refusals revert in place and never claim success (`footer_status`), click-through key is
disabled while its switch is off (`settings_window.rs:1393`), Btn rows read "label [action]", Lamp only on Start timer,
Start/pause, I drank a glass, Import backup and guide Next (one per page), there are no tooltips, no UIA work, and the displays map
matches its spec.

## Rearrangement spec (one Sonnet implementer, `routes.rs` + small edits)

Rail order is unchanged (General, Appearance, Dock, Notch, Timers & water, Weather, Prayer, Limits & agents, Hotkeys, About).
Only cards move; no control is added or removed, and every ID keeps one home.

- **General** / Where ROQA shows up. → Show ROQA · Displays · Behaviour (Start with Windows, Hide from screen sharing,
  Hide in full screen, Reminder sounds, Click through…, Click-through key) · **Edge timing** (Reveal delay, Hide delay; moved from
  Appearance) · **Get started** (moved last). `DISPLAYS_CARD = 1`; step 0 copy "Use Displays above."
- **Appearance** / Make ROQA feel like yours. → Theme (Theme, Match Windows accent colour) · Motion (Animation speed).
- **Dock** › Buttons → one card "Dock buttons": DBTN+0…+6, then Volume button, Brightness button. Layout, Widgets and Apps are unchanged.
- **Notch** › Tabs and tiles → Tabs · **Tab order** (Tab to move, Move earlier, Move later; captions "Toward the first tab" /
  "Toward the last tab"; empty text "No tabs on.") · Calendar, system and battery.
- **Limits & agents** › Limits → **Dock** (Show AI limits in the dock, Antigravity models) · Permissions · Claude Code.
  › Agent status → ASK_BTN left label "Claude Code questions".
- **Hotkeys** → one card Shortcuts, its last row the Note "Win+number belongs to Windows."
- Copy: apply table 6. Search: finding 1.
- Tests to update: `routes.rs` `spec()`. General gains REVEAL and HIDE after CLICK_KEY, and the GUIDE_* ids move to its end.
  Appearance becomes `[THEME, MATCH_ACCENT, ANIM]`. The total stays 132. Also update `window_tests.rs` wherever it pins
  `DISPLAYS_CARD`, card indexes or the old copy. Add a search test for "cursor". Run `scripts\verify.ps1`; give the byte delta.
- Flows to recheck by hand (second monitor): first run opens General with the guide revealed at the bottom; search
  "cursor", "reveal" and "tab order" land on their controls; refused last display or last surface still reverts in place.

## Out of scope

- `cook/stills/r21/22-settings-scrolled.png` shows the same unscrolled view as `20-settings-general.png`, so the capture
  never scrolled. That is a `cook/tools` capture issue.
- `place.rs`, `scroll.rs` and `settings_bridge.rs` have uncommitted edits from another thread. Before applying, the implementer
  must check that this work does not collide with them.
