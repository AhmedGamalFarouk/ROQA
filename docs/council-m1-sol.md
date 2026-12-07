# Settings critique and rearrangement

⚠️ DEGRADED: single-context (delegated native Windows review; static evidence only).

**UX score: 5.0/10.** Krug’s orientation test passes at normal size: the title, current destination and Close are clear. Nielsen deductions: navigation at compact widths (−2), mismatch between actions and feedback (−2), and search discoverability (−1). This is a heuristic score, not a user-test result.

**Evidence:** scoped working source (`7537efc` plus existing edits); approved Settings and display-map designs; ROQA’s brand and critic rubric. I inspected `cook/stills/r21` Classic and Light Settings captures from December 1, 2026 (`4165db4`), plus compact Prayer, Dock Apps and display fallback mocks. The r21 open-combo still shows General without a menu; older stills and design mocks do not prove current input. Graphify has no existing project graph; none was generated. Brandkit informs the identity check, not a new identity.

## Ranked findings

| Severity | Evidence and failure | Smallest fix |
|---|---|---|
| 3 · Major | `src/settings_window.rs:1956`, `src/settings_window/view.rs:43`: local tabs occupy one unbounded line. At 320 DIP the Dock strip has about 282 DIP available; padding and gaps consume 178 DIP before labels. The last tab, Apps, can be clipped or outside the client with no horizontal navigation. Larger text compounds this. Source-derived, not observed live. | Measure the strip. When it does not fit, reuse the owner-drawn picker pattern as a local-page chooser in the same band. Keep the category picker separate and preserve selection and keyboard focus. |
| 3 · Major | `src/settings_window.rs:1721`, `src/settings_window.rs:1454`, `src/settings.rs:156`: Reset paints defaults into controls, then reads those controls into a clone of the old settings. Notch page order is edited separately (`src/settings_window/sohrus.rs:349`) and survives despite the every-setting promise. | Include default page order in the confirmed reset transaction and refresh its summary. Keep pins, the default No choice, and display protections. Use “Reset settings” and “Your pins stay.” |
| 2 · Moderate | `src/settings_window.rs:1513`, `src/settings_window.rs:1551`: malformed Shelf, Pomodoro and Water numbers silently revert; valid out-of-range values can change on blur. “Applied.” may imply the entered number was saved. The shift error does not identify its field. | Show ranges beside fields and identify the field and value kept or accepted on correction. Keep existing validation and prioritize correction feedback over “Applied.” |
| 2 · Moderate | `src/host/settings_bridge.rs:208`, `src/host/settings_bridge.rs:221`: Start and Pomodoro can fail because the Timer tab is off in a different destination. The user finds out only after acting. `src/settings_window/routes.rs:523` buries Prayer’s Media dependency in a caption. | Show “Turn on the Timer tab first.” and “Go to Timer tab” beside blocked actions. Use existing focus-by-control navigation; never enable it automatically. Give Prayer its own short Media requirement line. |
| 2 · Moderate | `src/settings_window/routes.rs:99`, `src/settings_window/routes.rs:707`, `src/settings_window/sohrus.rs:118`: About hides backups and reset. “Import file” and “Import backup” do not distinguish choosing from writing; the card also strips its review and result headings. | Name backups in the rail. Use “Choose backup” before picking, visible “Review backup” and “Backup imported” headings, and “Import backup” only to apply. Keep the Cancel, refresh, Undo and Keep states and safe focus. |
| 2 · Moderate | `src/settings_window/routes.rs:112`, `src/settings_window/routes.rs:139`: General leads with a replayable guide and a large map before everyday visibility settings; the Classic and Light stills cut off Behaviour after its first row. “Use Displays below” (`src/settings_window/sohrus.rs:248`) assumes the map is in view. | Lead with surface switches and daily settings. Move the collapsed guide last; its first step should focus Displays directly without toggling anything. |
| 2 · Moderate | `src/settings_window/search.rs:346`, `src/settings_window/paint.rs:97`: Classic’s search prompt is faint even though the field is prominent. The Classic still shows neutral glyph pixels near `#575757` against `#3A3A40` (about 1.6:1); Light fares visibly better. | Draw the empty cue with readable Settings ink and system colors in contrast mode. Keep the native edit, current result ranking and keyboard behavior. |
| 2 · Moderate | `src/settings_window/routes.rs:377`, `src/settings_window/routes.rs:405`: Tabs and tiles mixes enabling pages, reordering pages and unrelated calendar/system values. Shelf appears here as a page toggle and in Behaviour as a separate group. | Split Notch into Behaviour / Pages / Tiles. Group visibility, order and Shelf under Pages. |
| 1 · Minor | `src/settings_window.rs:851`, `src/host/settings_bridge.rs:179`: both pin move buttons stay enabled at endpoints. Notch page order already disables impossible directions and reports the new position. | Match the notch pattern: disable the unavailable direction, preserve selection, show “Moved to 2 of 5.” Use “Pinned app.” |
| 1 · Minor | `src/settings_window/routes.rs:489`, `src/settings.rs:71`: “Leave empty for no weather” is inaccurate while automatic location works. Prayer also depends on this location. | Use “Automatic location takes priority.” and “City is used if detection fails.” Keep provider disclosure. In Prayer use “Uses your Weather location.” |

## Rearrangement for one implementation pass

**Rail:** General → Appearance → Dock → Notch → Timers & water → Weather → Prayer → Limits & agents → Hotkeys → Backups & info. Keep General first on open, the native caption, one viewport, steady header and footer, session offsets, and live application. Keep established Lamp exceptions, capsule controls and the approved display map/list fallback. No new setting, key, renderer, worker or timer.

| Destination | Page and group order |
|---|---|
| General | Show ROQA → Startup & visibility → Displays → Sounds & click-through → Get started. Keep the existing surface toggles, then startup, sharing and full-screen switches. Keep the map ahead of reminder sounds and click-through. First-run/replay still focuses the guide; first step adds “Go to Displays.” |
| Appearance | Theme → Motion → Edge timing. Add “For the dock and notch.” No Windows animation toggle. |
| Dock | Layout → Buttons → Widgets → Apps. In Apps, Pinned apps before Hidden apps, with “Show in dock” next to its picker. |
| Notch | Behaviour: Opening → In the notch. Pages: Show pages → Page order → Shelf. Tiles: calendar, system and battery. No drag reorder. |
| Timers & water | Timer: duration → finish sound → start. Pomodoro: timing → controls. Water: Today and “I drank a glass” → Reminders. |
| Weather / Prayer | Weather: automatic location → fallback city → units. Prayer: Reminders → Sound → Time adjustments → Dock. Keep Browse and Test next to the sound picker; name the shared shift range once. |
| Limits & agents / Hotkeys | Keep existing pages, permissions, shortcut bindings and conflict handling. |
| Backups & info | Backups first: choose/review/import, result/undo, export. About second: version → online disclosure → diagnostics → reset. Keep risky actions separate from export. |

**Implementation boundaries.** Edit the route table and existing Settings helpers; preserve control IDs and persistence. Keep General at page zero; update `DISPLAYS_CARD` and create monitor controls at that card instead of after the notch switch (`src/settings_window.rs:1196`), so Tab order follows the layout. Search already builds from route/card metadata. Keep old terms as aliases where needed, bind display results to device identity, and verify backup hits focus the correct active state. Reuse existing control focus for navigation links. Do not shrink fonts to fit tabs. New labels and sentences stay at seven words or fewer.

**Acceptance checks for implementation:** at 320 × 472 DIP and larger text, reach every local page by pointer and keyboard. Check guide-to-Displays focus, normal Tab order, and last-display refusal. Recover from Timer off without starting anything. Exercise malformed and ranged numbers, both pin endpoints, and backup choose/review/cancel, stale refresh, apply/undo and keep. Verify Reset restores notch order but leaves pins. Check the search cue in Classic, Light and contrast mode; “restore” and “Display 2” must navigate without acting. None of these were run in this review.

## Visual rubric and scope

From the Classic and Light stills only: **shape 8.0** (consistent rounded controls); **color 7.0** (disciplined Lamp, faint dark cue); **motion N/A**; **icons 8.0** (coherent outlines); **type 7.5** (strong headings, faint cue); **coherence 8.0** (same eyes and shape in both palettes). At an inferred 8 px blur, the paired Lamp eyes and quiet rail should still read as ROQA; no blur render was performed.

**Out of scope:** Windows display-identify overlays; changes to backup format, hooks, timer engine or weather provider; Windows animation policy, dock tooltips and UI Automation; live input, contrast-mode and multi-monitor verification. Questions skipped: delegated brief requires a read-only critique, not an approval round.
