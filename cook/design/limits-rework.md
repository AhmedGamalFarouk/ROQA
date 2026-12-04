# Limits rework (design spec, 2026-12-02)

Designer spec for an implement worker (Sonnet). Build to this; do not redesign. DIP unless marked.
Keeps: the dock Limits glyph, the capsule popup (250 wide, pad 6, row 34, radius 23), thin bars from `limits-icons-polish.md` section A, palette and anchor. Nothing here changes the notch (Limits has no notch tab).

## Stills (source `limits-rework/mock.html`, 2x, headless Chrome)
| still | shows |
|---|---|
| `limits-rework/limits-states.png` | 1 fresh, 2 awaiting + failed + Refresh hover, 3 manual refresh running, 4 no reading / permission off |
| `limits-rework/limits-themes.png` | state 2 in Classic, Midnight, Light |
| `limits-rework/limits-flow.png` | rest, hover glance, click, click Refresh |
Re-render: `chrome --headless=new --force-device-scale-factor=2 --window-size=1300,820 --screenshot=<png> "mock.html?v=states|themes|flow"`.

## 1. Interaction (the contract)
| input | result | may start codex / agy? |
|---|---|---|
| pointer rests on Limits dock button (existing hover delay) | glance popup, last-known rows at once | no |
| click the dock button | popup opens at once (no hover wait); if the glance is already showing it stays: the press is not a dismissal (`hover_popup_message` keeps it) and the release runs `open_limits`, which cancels any pending close. It never toggles closed (built: unlike Moon) | no |
| click the Refresh row | one manual read, popup stays | yes, only what Settings allow |
| pointer leaves button and popup | closes after the existing 180 ms; an unfinished read is cancelled (already: `refresh_limits` calls `limits_io.cancel()`) | n/a |
Priority: Refresh row click > dock button click > hover. A click on the dock button never refreshes (today it does: remove `start_limits(.., true)` from `press_button`). Esc and outside click behave as every dock popup does today; add nothing.
Cancel is not a failure: a cancelled run (`Outcome.cancelled`) leaves rows, captions and "Failed" untouched, and gives back its manual cooldown so the next Refresh starts. Each job has its own cancel flag (`limits_os::Io`), so a cancelled worker still winding down is never revived by the next job; a late outcome of an older job is ignored by id.
Refresh while a passive read runs (hover or click-open): it is queued once (`Limits::queued`), the row shows `Reading...` and ignores clicks, and it starts when that read ends (`refresh_limits`). Closing the popup drops it. Inside the 30 s cooldown nothing is queued. `refresh_limits` runs after `refresh_hover_popup`, so an expired popup is closed before any queued Refresh starts. A new popup drops the old one's waiting Refresh and cancels its leftover read; its own passive read waits (`Limits::pending`) until that worker has ended. A Settings change (permissions, group) cancels the running job, voids its answers by job id (through off/on) and queues one fresh passive read. Codex is due by its reading's `as_of` (15 min); a failed attempt backs off 15 min.

### No surprise process launches
- Override of the first draft (performance and owner-permission rule, kept as built): the permission-gated automatic Codex fallback stays. `limits_os.rs` Codex asks the app server when `allow_codex` and (`manual`, or the read is due and the log tail has no fresh answer). A fresh Codex reading (not due, not manual) returns before the directory scan: no scan, no process. Antigravity is manual-only and never launches passively.
- One short-lived worker, no per-provider threads. It publishes each tool's answer as it has it (`Outcome.partial`, one wake each), then one last outcome ends the run, so a slow Antigravity never delays Claude or Codex.
- Not built: skipping the worker on a fully warm reopen. Claude's file stamp must be checked on every open (Claude Code rewrites it all the time), so the worker still starts; it is two file stats.
- Refresh runs `Limits::start(now, true, ..)` as today; permission switches still gate codex and agy. Claude is always a file read.
- Update the tests that assume an automatic Codex ask when `due[1]` (`refresh_policy_reads_on_change_or_age_and_respects_the_cooldown`).

## 2. Rows (reuse what exists)
Order: per provider a header, then its windows, then one Refresh row last. Bars, label, percent, track, fill, hover capsule: exactly `limits-icons-polish.md` section A.

| row | item | text / look |
|---|---|---|
| provider header | new `Item::LimitHead` (not `Item::Head`: a Head first row turns the popup into a 304 wide widget card), titles `"Claude\tas of 1:09 pm"` | title 13/500 ink, caption 12/400 ink 70 %, trailing, tabular, in a 34 high row. Replaces today's `Item::Label` "Claude, as of ..." |
| used window | `Item::Limit(pct)` unchanged | thin bar, label `"5h, resets 1:30 pm"`, percent |
| expired window | new `Item::LimitWait` | label `"5h, awaiting update"` (week: `"Week, awaiting update"`), no percent, track only at ink 10 % (`trk2`; Light 20 %), no fill, no hover capsule. Never `0%`. |
| quiet line (no reading, off) | `Item::Label` | as today, copy below |
| Refresh | new `Item::Refresh` | see 3 |

`limits.rs`: `Line::Reset` stops producing `Some(0)`; `popup_rows` returns an enum row kind (Head, Bar(u8), Wait, Note, Refresh) instead of `(String, Option<u8>)`. The `reset at` label is dropped (the time has passed; the new reading brings the next one).

## 3. Refresh row
Full-row capsule, 34 high, inside the pad (same width as other rows), resting fill ink 8 % (Light 7 %). Left 12: refresh glyph 16 DIP, stroke 1.75, round caps, path (24 grid) `M20 12a8 8 0 1 1-2.34-5.66M20 4v4.5h-4.5`, ink. Text `Refresh` at left 36, 13/500, ink. No accent at rest. Hover: the existing 22 % accent capsule (as every row). Add the glyph as `Glyph::Refresh` in `graphics/glyphs.rs` (same builder).
| state | look |
|---|---|
| idle | as above |
| a manual read is running | text `Reading...`, glyph and text ink 45 %, fill ink 5 %, no hover, click ignored |
| cooldown (`COOLDOWN_SECS` 30) | looks idle; a click does nothing (`Limits::start` returns `None`); the header captions already show the fresh time. Known shortcut: no feedback, upgrade only if the owner asks. |
Always present, even with no reading or permissions off (it then refreshes only what Settings allow; shown in still 4).
Click path: mirror how `Item::Widget` clicks reach the host, then `self.start_limits(limits_os::now(), true)`. The popup relists on `rev` as today.

## 4. Header captions (the only per-provider state)
Computed in `limits::view` into `RowView.caption`; all on the `Head` row.
| condition | caption |
|---|---|
| fresh | `as of 1:09 pm` |
| older than `STALE_SECS` | `23 min ago` / `2 h ago` (as `as_of` today) |
| this provider's read is running | `Reading...` |
| last refresh failed, last-known kept | `Failed, 23 min ago` (age of the kept reading) |
| no reading / off | `No reading` / `Off` |
"This provider's read is running" is per provider: Codex when `allow_codex && (manual || due)` (a due passive read may ask the app server), Agy when `allow_agy && manual`, Claude never. `Limits::reading_now: [bool; 3]` is set in `start`, cleared per tool as its answer is published and wholly when the run ends. The global `refreshing` flag is gone; `View.busy` only drives the Refresh row (running or queued). "Reading..." replaces the caption of a tool that already has a row; a tool with no row yet shows the quiet `Reading...` line instead.
Numbers never dim, blank or change colour in any state: stale and failed bars keep full ink and full accent. The caption is the whole signal.

## 5. Last-known survives a failed refresh
A failed refresh keeps the last good reading and marks it failed. Revoking permission clears the affected reading, and changing the Antigravity group clears its old reading. A local Codex miss while permission is already off is not a revocation. If Codex live refresh fails, its log can replace the cached reading only when the log reading is newer. When a provider is loading with no saved reading, its quiet line says `Reading...` instead of showing the old prompt.
Age text uses `Snap.as_of` of the kept reading, so it keeps growing; no timer: it refreshes on popup open and on any `rev` change.

## 6. Copy (7 words or fewer, no em dashes)
| const | now | new |
|---|---|---|
| `NO_CODEX` | `No Codex limits yet. Click to refresh` | `No Codex limits yet. Try Refresh` |
| `ASK_AGY` | `Click to read Antigravity` | `Refresh to read Antigravity` |
| `OFF_CODEX`, `OFF_AGY`, `NO_AGY`, `NO_CLAUDE` | unchanged | unchanged |
Header caption words: `Reading...`, `Failed, 23 min ago`, `No reading`, `Off` (quiet rows keep their reason text).

## 7. Themes
Surface and ink only; accent rule unchanged (fill and hover capsule). See `limits-themes.png`: Classic, Midnight, Light. Frosted tint and Liquid glass use the polish spec values with the same Refresh fill (ink 8 %).

## Build list
1. `limits.rs`: caption, `failed`, `reading_now`, row enum, `Line::Reset` becomes awaiting, copy; update tests.
2. `limits_os.rs`: `ask` rule (section 1).
3. `dock_menu.rs`: `Item::LimitWait`, `Item::Refresh` (paint, click, no hover on wait/busy); `Head` rows for headers. `glyphs.rs`: `Refresh` glyph + parse test.
4. `host.rs` / `host/menus.rs`: `limits_items` from the new rows; `press_button` Limits to `open_limits`; the dock-button press keeps the glance; Refresh click to `start_limits(.., true)`.
5. `scripts\verify.ps1`; exe byte delta in the report.
6. Live check on the second monitor (`scripts\run.ps1 start -Test`): fresh hover (no Codex scan or process, no Antigravity process), click after hover, Refresh, leave mid-read, offline Codex, awaiting window, and Refresh visibility at high DPI. Then one capture round.

## Self-review (cook/RUBRIC.md)
Shape 8.7 (capsule rows, no outline). Colour 8.6 (accent only on fill and hover capsule; Refresh is ink). Motion n/a (no new motion; reveal and relist as today). Icon set 8.5 (one stroke 1.75). Typography 8.5 (header hierarchy). Coherence 8.7 (reuses Limit, the hover capsule, the shared hover popup).
## Open (owner)
- Cooldown click gives no feedback (section 3).
- Hover no longer refreshes Codex on its own; a Codex reading older than 15 minutes needs Refresh.
