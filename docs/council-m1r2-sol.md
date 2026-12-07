# Settings re-review: `435d3f2`

**Score: 7/10, static review.** Compact keyboard continuity costs two points; remaining feedback and recovery gaps cost one. No app launch, build, or runtime check. Lines refer to the commit, not concurrent edits.

## Findings, most severe first

1. **Blocking for compact keyboard acceptance.** `src/settings_window.rs:2043` swaps local tabs and picker without handing off focus when the focused control hides. `src/settings_window/keyboard.rs:123` gives ordinary pickers explicit Enter/Space handling but excludes the new picker, which is not in `items`. Transfer focus to the picker or selected tab after showing it, and include `self.pick` in the keyboard branch. The test at `src/settings_window/window_tests.rs:811` sends a synthetic selection event; it exercises neither keyboard input nor resizing across the threshold.
2. **Moderate: numbers still change without useful feedback.** `src/settings_window.rs:1561` silently keeps the prior Shelf/Pomodoro/Water values on empty or invalid input and clamps out-of-range values. A Water end hour in the printed range can rise to stay after the start (`src/water.rs:26`). The prayer shift footer (`src/settings_window.rs:2195`) names no field or kept value. Show the edited field and final value on correction; state the end-after-start rule beside the Water end hour.
3. **Moderate: Timer recovery stops at the instruction.** `src/host/settings_bridge.rs:196` and `:209` explain the disabled Timer tab only after invoking a control, with no navigation. Show the requirement beside Start and Pomodoro controls while the tab is off and link to the notch Timer toggle without enabling it. Prayer now states its Media dependency (`src/settings_window/routes.rs:512`).
4. **Minor: Reset still has an exception to defaults.** Notch order resets and pins stay, but `src/settings_window.rs:1583` retains exclusions for disconnected displays. A previously disabled display stays off on reconnect. If Reset means all defaults, seed it from `Settings::default()` and keep last-display protection; otherwise disclose the exception. An order-only reset also sets `self.change` after the footer decision (`src/settings_window.rs:1621`); use the same transaction for normal feedback.
5. **Minor: pin guards pass; move feedback is absent.** `src/host/settings_bridge.rs:166` keeps the moved pin selected but gives no confirmation; `src/settings_window/routes.rs:294` still says “Pin to move.” Use “Pinned app” and report “Moved to 2 of 5.” after a successful move.
6. **Minor: Weather copy loses precision.** `src/settings_window/routes.rs:482` implies a city is used only when detection fails, but city-only is supported (`src/weather.rs:515`). The next line no longer names the data sent. Use “Used when automatic location is unavailable.” and name the city or coordinates in the Open-Meteo disclosure.
7. **Minor: two captions still exceed seven words.** `src/settings_window/routes.rs:218` and `:450` have eight words each. Use “For a full-width dock” and “Drink reminders during your active hours.” Leave the safety-review dialog intact.

## Accepted checks

| Check | Static result |
|---|---|
| Reset restores notch order, keeps pins | Pass. Default order reaches the host through settings, not pin edits. Confirmation defaults to No and connected-display safeguards remain. See finding 4 for broader reset wording. |
| Compact local pages | Width fallback and page selection work in code; the picker has its own ID and Tab stop. Keyboard/focus acceptance remains open. |
| Search by agent name | Pass. Labels distinguish hook results; tests cover Cursor, Codex hook and Tab order. Search cue uses Settings ink, including the contrast palette; rendering was not checked. |
| Get started last; Go to Displays | Pass. The card is last. Step one focuses and reveals the first display toggle without changing it, with the notch switch as a no-display fallback. First-run and replay retain the same guide reveal path. |
| Pin endpoints | Pass with the feedback gap above. Empty and single-pin lists disable impossible moves; both endpoints and the middle are covered by a test. |
| Grouping, tab names, focus-ring copy | Pass. Dock buttons, Limits Dock and Hotkeys Shortcuts groups are merged; Tab order names are consistent; the comment now says ink ring. |
| Backup choice vs. apply | Pass. “Choose backup” is updated in route and live control; “Import backup” applies. Headings are painted separately (`src/settings_window/place.rs:173`); safe focus and cancel/undo states remain. |
| Numeric ranges, dependencies and short copy | Partial; see findings 2, 3, 6 and 7. Timer input format remains in its own caption. |

The three explicit non-changes were excluded. `git show 435d3f2 --check` found no whitespace errors. The existing release exe predates the commit; no measured byte delta. After fixes, check keyboard input and search contrast live on the second monitor and run `scripts/verify.ps1`.
