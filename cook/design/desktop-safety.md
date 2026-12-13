# Desktop safety: trial, recovery and display scope

Status: spec for owner review. Designer: Opus 5.5 worker, 2026-12-13.
Covers module 02 proposals #3, #4, #5 and #6 (`reports/modules/02-desktop-safety.md` §6), with the owner answers of 2026-12-13: taskbar hiding stays on by default; when ROQA loses its last enabled screen (or both surfaces are hidden) the taskbar comes back until ROQA is back, then hides again; trial 15 seconds; no screen-reader work.
Base: `cook/brand/BRAND.md` §§2–4, 7–10 and `cook/design/spacing-system.md` (approved): rows 44/56, page margin 24 on both sides, text edge 16, card label 20 + 8, card radius 12, footer 56 with Close 12 from the bottom, controls 32.
Stills: `cook/design/desktop-safety/*.png`, drawn by `desktop-safety/render.py` from the shipped palette and font (no live captures; another worker was capturing).

## The one idea

Everything about the taskbar lives in **one place: the Settings footer**. It already holds the status line ("Changes apply as you go.", `settings_window.rs::DEFAULT_STATUS`) and Close. It is visible on every page and tab, never scrolls, and does not move when the taskbar hides (unless Settings is maximized, see below). The trial question, its countdown, the relaunch way back and every outcome message use that slot. Nothing new floats over the desktop, and nothing competes with page content above the fold.

The switch itself stays where it is (Dock › Layout › Windows) and its caption now says the scope.

## Copy (every string, 7 words or fewer, no em dashes, no exclamation marks)

| Where | Text | Words |
|---|---|---|
| Switch caption, normal | On every display while ROQA shows. | 6 |
| Switch caption, paused (#2) | Back until ROQA shows again. | 5 |
| Switch caption, guard failed (#3) | Couldn’t hide it safely. Taskbar stays. | 6 |
| Footer, preflight | Checking the way back. / Your taskbar stays until it’s safe. | 4 / 6 |
| Footer, trial | Keep this desktop? / Windows returns in 15 seconds. | 3 / 5 |
| Footer, last second | Keep this desktop? / Windows returns in 1 second. | 3 / 5 |
| Footer, kept | Desktop kept. | 2 |
| Footer, Restore pressed or Escape | Taskbar is back. | 3 |
| Footer, timed out | Time ran out. Taskbar is back. | 6 |
| Footer, display lost during trial | Display changed. Taskbar is back. | 5 |
| Footer, locked during trial | Screen locked. Taskbar is back. | 5 |
| Footer, conflicting edit (switch, import, undo) | Settings changed. Taskbar is back. | 5 |
| Footer, Settings could not show (no hide happens) | Couldn’t show Settings. Taskbar stays. | 5 |
| Footer, relaunch while hiding | Taskbar is hidden. / Bring it back any time. | 3 / 5 |
| Footer, relaunch while ROQA hidden | ROQA is hidden. / Your taskbar is back for now. | 3 / 6 |
| Footer, save failed | Back for now. / Couldn’t save the change. | 3 / 4 |
| Footer, Windows did not show it | Taskbar still hidden. / Quitting ROQA brings it back. | 3 / 4 |
| Buttons | Restore, Keep, Show taskbar, Show ROQA, Try again, Quit ROQA, Close | 1–2 |
| Map legend | ROQA · Windows taskbar (hidden) | 1 / 3 |
| Map note, an off display while hiding | Off displays lose their taskbar too. | 6 |
| Map note, paused (#2) | Taskbar back until ROQA has a screen. | 7 |
| List fallback captions | Dock and notch · No ROQA. Taskbar hidden. | 3 / 4 |

Outcome messages stay until the next change, page switch or Settings close: no timer clears them.

## #3 and #4: the trial

| State | Still | What shows |
|---|---|---|
| Before | `01-row-scope.png` | Switch row with the new scope caption. Footer normal. |
| Preflight | `02-preflight.png` | The switch moves to on. Footer: two lines, Restore only (focused). No Keep yet: Keep appears only once the taskbar is actually hidden, so nobody confirms a change that has not happened. In practice this lasts milliseconds; it exists so a slow watcher start never shows a countdown for nothing. |
| Guard failed (#3) | `03-watcher-failure.png` | Live apply: the switch goes back to off, the caption becomes the warning glyph + ink text (brand §3: errors are copy and ink, never red). Focus returns to the row. At startup with a saved on: the switch stays on (the person's choice), the same caption shows, and toggling off and on retries. Nothing is saved by the failure. |
| 15 seconds | `04-trial-15.png` | Footer left: “Keep this desktop?” (13/600) over “Windows returns in 15 seconds.” (12, secondary ink, tabular digits). Right: Restore (neutral fill, initial focus), Keep (Lamp, rightmost: the one primary action, it is what the person asked for). |
| Final second | `05-trial-1.png` | Same layout, singular “1 second.”. No colour change, no ring, no pulse. |
| Kept | `06-kept.png` | Footer: “Desktop kept.” and Close. Focus back on the switch row. |
| Restored | `07-restored.png` | Switch off, footer “Taskbar is back.”, focus back on the switch row. |
| Timed out | `08-timed-out.png` | As restored, with “Time ran out. Taskbar is back.” Repeatable: flipping the switch starts a fresh trial. |
| Interrupted | `09-interrupted.png` | Display lost (shown), lock, conflicting edit: switch off, the matching line from the copy table. Closing Settings or quitting during the trial restores silently (no window left to show a line). |
| Light | `10-trial-light.png` | Same in Light; Keep uses `#9A5200` with white ink. |
| Narrow, large text | `11-trial-narrow-large.png` | When the status text plus 8 plus both buttons do not fit the content width, the footer stacks: two text lines, 12, then the buttons right-aligned. Footer height = 16 + text + 12 + 32 + 12, rounded up to a multiple of 4 (108 at 100% text, 124 at 150%). The page area shrinks; nothing overlaps. |
| Keyboard | `12-trial-keyboard.png` | Marks: 1 initial focus, 2 next Tab, 3 then the page order as today, 4 where focus returns after the trial ends. |

### Where the confirmation stays visible as the work area changes

In the footer of the Settings window on the display where the switch was flipped. A normal (restored-size) window does not move when the taskbar hides or returns, so the footer stays put. A maximized Settings grows by the taskbar's height when it hides, so its footer moves down once at the start and up once on restore; focus and the countdown are unaffected. Accepted rather than adding a second surface. If Settings is minimized, closed or on a display that goes away, the trial ends as Restore (§4 of the module: “failed presentation drops it”).

### Keyboard and pointer rules

- Initial focus: Restore. Enter or Space on it restores.
- Tab order: Restore, Keep, then the existing order (search, tabs, page rows). Shift+Tab reverses. Nonmodal: the rest of Settings stays usable, but any edit to the same switch, an import or an undo is a conflicting edit and restores.
- Escape: Restore (it does not close Settings during the trial). A second Escape behaves as today.
- Window close (title-bar X, Alt+F4): Restore, then close.
- No accidental confirmation: the key that flipped the switch (Space or Enter) does nothing in the footer until it has been released; held-key repeats are ignored. Keep needs a fresh key press while it has focus, or a full press and release with the pointer inside it. Keep is not armed during preflight.
- Expiry is checked before Keep is accepted (a Keep after 0 seconds is a timeout).
- Focus return: after Keep, Restore, timeout or interruption, focus goes back to the “Hide Windows taskbar” row, with the existing focus fill and ink tick (neutral, never Lamp).
- Focus look: the existing Settings keyboard cue (focused fill plus the 3 DIP ink tick inside the left end). On Keep the tick uses the ink-on-Lamp colour.

### Motion (`26-motion.png`)

The footer swaps content with the settle curve, 260 ms (fast motion 156 ms, no overshoot). The digits swap once a second with no tween, in both modes; the countdown redraws only the status text while Settings is visible (one host deadline, as §4 of the module says). The switch knob keeps its existing settle.

## #5: reopening ROQA as a way back

An intentional second launch opens the existing Settings window (`ShowSettings`) on the page it last showed, and the footer carries the action. Focus goes to the footer button only for that intentional launch; automatic starts and update launches never raise or focus anything.

| State | Still | What shows |
|---|---|---|
| Hiding active | `14-reopen-active.png` | “Taskbar is hidden.” / “Bring it back any time.” Buttons: Close, Show taskbar (neutral, focused, rightmost). Show taskbar turns the switch off and saves. Neutral, not Lamp: Lamp stays reserved for the page's own primary and the trial's Keep. |
| Both surfaces hidden | `13-reopen-hidden.png` | By the owner's #2 answer the taskbar is already back. Caption: “Back until ROQA shows again.”. Footer: “ROQA is hidden.” / “Your taskbar is back for now.” Button: Show ROQA (brings dock and notch back; the taskbar hides again by itself). |
| Already open, off-screen | `15-reopen-offscreen.png` | The window moves to a connected work area: the display under the pointer, else the one ROQA last used, else the primary; same size, clamped to fit. (Diagram, not product.) |
| Restored | `16-reopen-restored.png` | Switch off, “Taskbar is back.” shown only after ROQA sees the taskbar visible again; the request alone is never reported as success. |
| Save failed | `17-reopen-save-failed.png` | The taskbar is back now but the store kept on, so it would hide on the next start. “Back for now.” / “Couldn’t save the change.” Button: Try again (saves again). |
| Windows did not show it | `18-reopen-not-shown.png` | “Taskbar still hidden.” / “Quitting ROQA brings it back.” Button: Quit ROQA (the guard drop is the strongest restore we have). |
| Light | `19-reopen-light.png` | Same as hiding active, Light theme. |

Above the fold without competing: the footer is always on screen and outside the page, so it never pushes or covers a page's own primary action. Keyboard-only: relaunch, Enter. That is the whole recovery path.

## #6: what each display switch changes

The General › Displays map keeps its tiles and On/Off switches and gains shape plus words:

- **ROQA's shapes** on each On tile: a small capsule at the top (notch) and a wider capsule at the bottom (dock), in glyph ink. Off tiles have none.
- **Windows taskbar**: a thin full-width capsule along the tile's bottom, secondary ink, drawn only where Windows shows its taskbar. With hiding on, no tile has it, and the legend says “Windows taskbar (hidden)”.
- **Legend** inside the map card, bottom-left, 16 in: shape + word for both. Colour is never the only cue (filled vs absent shapes, plus words).
- **Why an off screen still loses its bar**: when hiding is on and any display is Off, one line under the card: “Off displays lose their taskbar too.” Hiding is global; per-screen taskbars are not a ROQA option, and the map never implies a clickable edge.

| State | Still | Notes |
|---|---|---|
| One screen | `20-scope-one.png` | One tile, notch + dock shapes, taskbar hidden. |
| Projector excluded | `21-scope-projector.png` | Laptop On, projector Off, the off-display line shows. |
| Stacked, mixed scales | `22-scope-stacked.png` | 2,560 × 1,440 at 125% over 1,920 × 1,080 at 100%. The map is at most 260 DIP tall and never above 0.16 DIP per screen pixel, so stacked screens stay inside the card. |
| Cramped fallback | `23-scope-cramped.png` | Light, 320 wide at 125%. Words only: one 56 row per display, “Display 1 · Primary” over “Dock and notch” or “No ROQA. Taskbar hidden.”, switch on the right. |
| Paused (#2) | `24-scope-paused.png` | The only connected screen is Off: no ROQA shapes, the taskbar strip is back, “Taskbar back until ROQA has a screen.” |
| Light | `25-scope-light.png` | Projector case in Light. |

**Minimum legible map:** every tile at least 136 × 104 DIP (number with “Primary”, size line, On/Off switch, and room for the notch and dock shapes). If the smallest tile would be smaller, or tiles overlap (today's `displays.rs::map` already returns `None` then), use the word list. Measured at the current DPI and text size, so large text falls back sooner.

## First launch: should it get “Keep this desktop?”

**Recommendation: no.** New installs hide the taskbar at once, with no trial.

- The trial asks “keep the change you just made?”. On first launch nobody made a change; the question would be about a default, which reads as a warning about ROQA itself.
- An unattended first start (installer finish, sign-in autostart) would time out and bring the taskbar back under the dock: exactly the two-bars-on-one-edge clash the owner chose the default to avoid, followed by a confusing flip.
- The trial needs Settings open and visible (module §4). Opening Settings on first launch competes with the first-run hello, which is the welcome.
- The first launch is already covered without it: #3 never hides without a working way back, #2 brings the taskbar back if ROQA loses its screen or is hidden, #5 makes relaunching ROQA a way back, quitting restores, and the hello's existing cue names the exit (“Right-click for Settings or Quit.”, `first-use.md` #3).

The trial runs for every off-to-on request after that, including a backup import or restore that turns hiding on.

Alternative (not recommended): show the trial inside the first-run hello. It costs a second onboarding step (cut by the module review) and still has the unattended timeout problem.

## Code map (for the implement worker; match on symbols)

| Surface | Where | Change |
|---|---|---|
| Switch caption | `src/settings_window/routes.rs` `HIDE_TASKBAR` row (“Closing ROQA puts your taskbar back.”) and test `taskbar_row_promises_only_closing` | New caption, paused caption, failure caption; update the test and the README line in the same commit. |
| Footer slot | `src/settings_window.rs` `DEFAULT_STATUS` status line and Close; `view.rs::frame` foot (56 per spacing spec) | Two-line status mode, up to two buttons left of or replacing Close, stacked mode when it does not fit. Reuse the owner-drawn push button (`draw.rs::draw_push`) with a Lamp variant for Keep. |
| Escape, close, key release | `src/settings_window/keyboard.rs` (Escape handling near the search and reset cases) | Escape = Restore while a trial is pending; ignore the initiating key until key-up. |
| Trial, guard, deadline | as module §4 (#3, #4) | No design change to their scope. One deadline; text redraw once a second only while visible. |
| Relaunch | as module §4 (#5) | Opens the last page, footer action focused only for an intentional launch. |
| Display map | `src/settings_window/displays.rs` `map`, `place_displays`, `draw` | Notch and dock capsules on On tiles, taskbar strip when shown, legend, the one-line note, 136 × 104 minimum with the word-list fallback. |

No new window, timer, thread or font. One new outline glyph: the warning triangle (brand §3 asks for it on errors, but Settings has no drawn one today; it only uses the Windows `MB_ICONWARNING` message box). Draw it on the 20 grid, stroke 1.75, ink, like the rest of the icon set.

## Open questions (recommendation first)

**Owner answer (2026-12-13):** take all seven recommendations.

1. **First launch trial.** Recommended: no (see above). Alternative: a trial inside the first-run hello.
2. **Where the trial lives.** Recommended: the Settings footer, the same slot on every page. Alternative: inline under the switch in the Windows card (closer to the cause, but it scrolls away and is off-page on other tabs).
3. **Keep in Lamp.** Recommended: Keep is the one Lamp action, Restore has focus (safe default, deliberate confirm). Alternative: both neutral, if the owner feels Lamp nudges people to keep.
4. **Guard failure at startup with a saved on.** Recommended: leave the switch on and show the failure caption (the person's choice survives; it retries next start or on a toggle). Alternative: flip it off and save.
5. **Relaunch lands on.** Recommended: the last page, with the action in the footer. Alternative: always jump to Dock › Layout.
6. **Maximized Settings footer moves by the taskbar height during a trial.** Recommended: accept it. Alternative: none cheap; pinning would need a second surface.
7. **Map minimum tile 136 × 104 DIP, words below that.** Recommended. Alternative: 120 × 88 with the dock and notch shapes dropped on small tiles (less legible scope).

## Mock limits

Stills are drawn, not captured: rail icons are approximate (the shared mock glyph set has ten shapes for twelve pages), the Dock › Layout card shows four of its six rows, and fonts render without OpenType tabular figures (Segoe UI Variable digits are already equal width). Large text is modelled as a 1.5 factor on every font size. No live check of work-area changes, maximized behaviour or relaunch focus was possible here.

## GSTACK REVIEW REPORT

| Runs | Status | Findings |
|---|---|---|
| design-review (worker, spec mode, no live site) | DONE_WITH_CONCERNS | 7 owner questions above; no browser audit (desktop app, no URL); outside voices not run (worker brief: no sub-agents) |
