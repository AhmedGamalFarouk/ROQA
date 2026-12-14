# ROQA | What deserves space on the desktop?

Product and UX field guide · December 13, 2026 · Windows 11

## Assumptions first

- **Audience:** a likely early user works across several windows, carries material between apps and dislikes losing their place. Some want a better taskbar; others want to keep Windows intact. Recruit both, don't average their preferences.
- **Value:** a successful interaction ends back in the user's work, usually in seconds. Time spent inside ROQA is a poor success metric.
- **Segments:** daily Muslim practice and coding-agent oversight could each be the main reason to install. Their relative importance is unknown. Test them with people who actually do those things.
- **Evidence limits:** I reviewed local documentation, selected behavior in the working source and saved Windows captures. Some files are being edited. Screens are snapshots, not proof of the shipping build. No live walkthrough, customer interviews, usage data or accessibility test. Problems below are hypotheses, not customer complaints. Each Check identifies a fact that could reverse the recommendation. If something already exists in the release, test discoverability before adding anything.

## The product bet

**Make ROQA the shortest way back to what you were doing.** The dock answers “where was I?”, the notch answers “what changed?”, and the Shelf answers “what was I carrying?” A timer, prayer or song may appear in several places but should have one state and one obvious way to act.

The strongest demonstration is not a tour. Take a screenshot, put it down, switch to a particular conversation and drag it into the draft. Then do it with files from two folders. If this isn't easier than Windows, more widgets won't rescue the pitch.

**A competing bet:** a companion for a day organized around prayer. Demonstrate verifying local times, working until the next prayer, receiving a discreet cue and resuming. If this drives repeat use, make that journey the first experience for that audience. Never infer it from language or location.

## How to slice the product

Split by the outcome a person can complete and the failure they need to recover from, not by tabs. A screenshot and a document belong together while being carried, but copied text needs a separate privacy decision. Prayer owns when an alert is due; Attention owns whether it interrupts a presentation.

| Order | Module | Journey | Boundary |
|---|---|---|---|
| 1 | First use | Launch → first useful result | Teaching, not ongoing preferences |
| 2 | Desktop safety | Change desktop → recover control | Windows, monitors, visibility and escape routes |
| 3 | Dock | Find app → right window | Launching, grouping and switching |
| 4 | Shelf | Collect → deliver files | File references, screenshots and downloads |
| 5 | Attention | Event arrives → act or defer | Priority, privacy and interruption rules |
| 6 | Navigation and Today | Open notch → know what's next | Finding pages and summarizing their state |
| 7 | Copied text | Capture → reuse or forget | OCR, retention and retrieval |
| 8 | Time and routines | Set intention → complete or reschedule | Focus, countdowns, stopwatch, reminders and water |
| 9 | Prayer and practice | Establish trust → observe a routine | Timing, Ramadan, adhkar, dhikr and optional records |
| 10 | Media and calls | Hear or speak → confirm destination | Sessions, mixer, output and microphone |
| 11 | Devices and system | Notice problem → correct it | Connectivity, brightness, power, batteries and readings |
| 12 | Weather and calendar | Check conditions → plan around them | Forecast, date, moon and location |
| 13 | Coding agents | Delegate → intervene or resume | Permissions, progress, limits and disconnect |
| 14 | Settings and ownership | Personalize → maintain or leave | Search, themes, shortcuts, backups, updates and removal |

Actions are ranked within each module. Start with the first action only. This is a review sequence, not a fourteen-project roadmap.

## 1. First use · Deliver a result before explaining the interface

**Today:** the replayable hello walks through opening, tabs, dropping and right-clicking. Clicking the instruction can advance it. That measures reading, not success.

1. **Replace the middle of the tour with one real task.** Invite a drop. After it succeeds, change the instruction to “Drag it into another app.” Offer “Try a timer instead” and “Skip”. Never require a personal file to finish onboarding.
2. Close with the escape route: show where to reopen Settings and quit. Leave startup, taskbar hiding and integrations for the moment someone wants them.

**Check:** ask why people installed before showing the tour. If they came for prayer or window switching, route them straight there. **Test:** can a newcomer get a useful result in 90 seconds and repeat it without the greeting? Count prompts needed, not slides viewed.

## 2. Desktop safety · Make trying ROQA reversible

**Today:** ROQA can hide the Windows taskbar, reserve space, auto-hide, change behavior in full screen and appear on selected monitors. Exit restoration assumes the user knows how to exit.

1. **Make taskbar replacement a trial.** On first hide, show “Keep this desktop?” with Keep, Restore and a countdown. Restore after 15 seconds without confirmation or immediately if that display disconnects. Keep recovery outside the hidden taskbar.
2. Preview the top and bottom edges in the monitor diagram. Test independent placement for a laptop with controls and a clean presentation display. Distinguish global effects from per-screen choices.
3. Challenge pointer-only access. Prototype keyboard entry, visible focus, screen-reader names, Escape back to the prior window and a still-motion option. Carry these through every module.

**Check:** confirm which changes are global and what happens on unplug, lock and restart. **Test:** hide the taskbar, disconnect the display, then recover without a tray icon or memorized shortcut. Any stranded user blocks rollout.

## 3. Dock · Find the document, not just the app

**Today:** pins, groups, recent apps, desktop filtering, thumbnails, lists and utility buttons share a strip. Windows already covers basic launching and switching [1].

1. **Optimize for similar windows.** Keep one-window activation direct. For multiple windows test the existing list with last-used marked, stable rows while open and a display hint only when needed. Preserve thumbnails for visually distinct content. Keep Close away from selection.
2. Test labels for ambiguous utility icons on keyboard focus or deliberate hover. Compare with the icon-only dock. Don't expand the entire dock on every pass.
3. Prototype “Open group” on existing folders. Reuse existing windows where unambiguous; show partial failures. Defer layout saving. PowerToys already tackles layout launch and documents inconsistent reuse across apps [2].

**Check:** compare the existing list and thumbnails before adding a picker. **Test:** find a named browser window among four across two screens, then reopen a work group. Compare wrong activations, accidental closes and duplicate launches against the taskbar and Alt+Tab.

## 4. Shelf · Make carrying files the signature interaction

**Today:** the empty view says “Drop a file here. It will wait.” File paths can survive a restart; screenshots are temporary. The existing row drag acts on visible eligible files, not necessarily the whole collection. The empty view teaches arrival, not departure.

1. **Teach the second half.** After a drop show “Drag out to attach” and “Original stays in place” for the staging step. Use “Remove from Shelf” rather than an ambiguous trash icon. Mark screenshots “Until quit”. Don't imply a destination cannot move a file.
2. Show scope before a batch drag: “Drag 2 shown” versus “Drag all 5”. Preview the eligible count, explain unavailable items and keep the selection after cancellation. Don't silently omit screenshots if the target requires files.
3. Give incoming downloads and screenshot previews the same “Keep on Shelf” action. For moved originals offer Locate or Remove. Don't create a private archive by default.

**Check:** verify actual drag formats in Explorer, webmail and chat. **Test:** collect five files from two folders, switch windows and attach all five once. Ask which originals remain and what survives restart. Compare with Explorer alone. Dropover demonstrates cross-app staging and direct actions on macOS [3], not Windows demand.

## 5. Attention · Let people predict interruptions

**Today:** one compact row carries media, device changes, downloads, reminders, agent prompts and personal notices. Dismissal protections and suppression rules already exist. Can users predict what happens when events compete?

1. **Define three outcomes: show now, leave a quiet indicator, expire.** A requested timer ending should not disappear behind a headphone update. An old permission request must never become an actionable stale button. Keep microphone state independent of the queue.
2. Add temporary “Quiet until…” with a preview of exceptions. During sharing suppress private text and thumbnails at the source, not just in capture output. Never replay a burst when quiet ends. Keep pending summaries in memory without message bodies.
3. Offer “Fewer like this” on low-value events. Change only that category, with Undo. Don't require users to find which settings page owns a notice.

**Check:** establish what Windows already handles and which cues people want to break through. **Test:** collide a timer, download, message and agent request during a presentation. Ask for predictions first. Require no private preview, no wrong approval and a recoverable timer. Windows Focus distinguishes priority notifications from ordinary interruptions [4].

## 6. Navigation and Today · Give the notch a home

**Today:** in the saved idle Media view the heading says Media, but the contents are a clock, date, eyes and next prayer. Today shows water, date and computer meters. The small icon rail demands recognition. Reordering helps experienced users more than newcomers.

1. **Test Home instead of idle Media.** With nothing playing show the next meaningful event and one action, such as “Focus ends 10:25 · Pause”. With nothing scheduled show the clock and a chosen shortcut. Keep playback controls in Media. Don't change a page someone is using.
2. Test a labeled picker on deliberate open, keeping the compact rail for repeat use. Show the page name on focus. Give every Today tile a route to full controls.
3. Challenge the existence of Today. If people prefer returning to their last page, merge the useful glance into the idle state and remove a destination. Keep the mascot where it doesn't displace an action.

**Check:** compare Home, last page and current behavior with identical data. **Test:** find the Shelf, check the next reminder and return to a running timer. Count wrong pages and unwanted page changes, not just preference votes.

## 7. Copied text · Make private capture understandable

**Today:** local OCR copies recognized text; Copied is memory-only, supports clearing and skips source-marked private data. That doesn't guarantee every sensitive string will be recognized.

1. **Put “Pause collection” beside Copied** with a visible paused state and resume time. Distinguish clearing ROQA from clearing Windows. Hide snippets during sharing.
2. After OCR show “Text copied” with Review and Retry. If nothing was recognized, preserve the old clipboard and say so. Distinguish a shortened preview from shortened stored content.
3. Test typing to filter before expanding history. Investigate app exclusions if sources don't mark private copies reliably. Never promise perfect source identification.

**Check:** verify length limits, clipboard-manager interactions and clearing behavior. **Test:** use synthetic sensitive text, a long paragraph and an empty selection. Ask what another app can still paste after each action. Raycast documents history search, an on/off switch and app exclusions [5]. A timed pause is my proposal for ROQA.

## 8. Time and routines · Help people finish and resume

**Today:** Timer combines duration presets, Focus, Remind and Stopwatch. Water has separate tracking and reminders. Snooze already exists. The screen emphasizes duration before intention.

1. **Make Focus optionally change the working environment.** Preview “25 min · quiet ROQA · 5 min break”. On pause, completion or cancellation restore only what the session changed. Start with ROQA notices, not system-wide settings. Windows Focus already pairs timing with fewer interruptions [4].
2. Give future reminders a visible due time and a place to review, edit and cancel. State whether quitting loses them before confirmation. A reminder for tomorrow that vanishes tonight is worse than an explicit session-only limit.
3. Let water nudges wait for a break within a chosen window. Offer Undo after logging, including from Today. Don't stack missed nudges.

**Check:** verify persistence, simultaneous timers and sleep behavior. **Test:** start Focus, set a reminder, sleep past its deadline and resume. Expect one understandable result per event and no permanent preference change.

## 9. Prayer and practice · Earn confidence before asking for habits

**Today:** calculation methods, minute adjustments, Ramadan, Friday, tracking and adhkar are unusually deep. The captured view highlights the next prayer but not the basis for its time.

1. **Add “Why this time?”** Show city, local date, time zone, method and adjustment together. Preview the next several times before saving changes. Distinguish calculated prayer start from congregation time. Never silently modify one to approximate the other.
2. Let users compare a trusted timetable value on a particular date. Check several dates before suggesting a recurring adjustment. If demand warrants, investigate mosque schedules separately. MAWAQIT emphasizes mosque-managed times [6].
3. Separate “Tell me when” from “Help me practice”. Offer quiet reading, counter and optional tracking independently. Resume interrupted reading without requiring streaks. Preview what Ramadan or Friday adds before enabling alerts.

**Check:** recruit people using different conventions, travelers and Arabic readers. Ask what source they trust. **Test:** explain a seven-minute discrepancy, change city and return home. Confirm the intended adjustment, Hijri date and next alert. Have knowledgeable users review wording; don't infer correctness from competitors.

## 10. Media and calls · Name what a control changes

**Today:** playback, lyrics, volume, per-app audio, output switching and microphone controls span several entry points. A muted recording device and a muted meeting are different claims.

1. **Name the target in feedback.** “Headset mic muted” is better than “Muted”. Distinguish device mute from a meeting app's own state. If an action fails show the confirmed state, not an optimistic checkmark.
2. Reuse one recognizable output selector in Media and Volume. With two players show the controlled app and let users choose before scrubbing. Keep the source stable during interaction.
3. When headphones disconnect, show the new route and a corrective action. Test whether users want playback paused. Never resume audio they paused themselves.

**Check:** which sessions and devices reliably expose state? **Test:** play music, join a test call, mute, unplug the headset and identify what others can hear. Check device and app states independently.

## 11. Devices and system · Turn readings into decisions

**Today:** Command Center, batteries, per-display brightness, meters and Keep Awake provide breadth. A number without a target or remedy is weak use of permanent screen space.

1. **Name the display beside brightness and the device beside connection status.** Distinguish pending, confirmed, unavailable and failed. Explain unsupported displays instead of leaving a slider that appears to work.
2. Make Keep Awake self-expiring by default with a visible end time and Stop. Offer a Windows route for unsupported network or hardware actions. Never show unknown battery as zero.
3. Test removing meters from the default Today composition. Keep detail on demand. Offer a relevant system shortcut rather than more monitoring.

**Check:** test a laptop, external monitor and receiver exposing no battery. **Test:** dim only the external screen, start a temporary awake period and reconnect a device. Can users tell what changed without opening another tool?

## 12. Weather and calendar · Answer a time-bound question

**Today:** weather has hourly data and a multi-day forecast behind a calendar glyph; the dock also has an actual calendar. One symbol means two destinations.

1. **Label the weather action “Next 4 days”.** Reserve the calendar identity for dates. Put city and freshness near the forecast, especially offline. Never present old conditions as current.
2. Test a decision line like “Rain likely after 4 pm” against the hourly strip, only if available data supports the claim. Keep selected dates consistent across views and moon detail secondary unless sought frequently.
3. Separate a temporary forecast lookup from changing the location used for prayer. If settings are shared, explain the scope before applying.

**Check:** verify location independence and forecast fields. **Test:** look up another city's weekend forecast, return offline and confirm today's prayer location and last successful weather update.

## 13. Coding agents · Make interventions safe to understand

**Today:** several integrations report status, some expose usage limits and Claude Code can request approval. A compact Allow button is a poor substitute for understanding the work being approved.

1. **Show agent, project, action and consequence together.** If the request cannot be described accurately in the available space, show “Review in app” instead of one-tap approval. Never swap a request beneath a pointer. Expired requests lose their actions.
2. Separate “Needs you” from “Working” and “Finished”. Return to the right session when identifiable; otherwise show a chooser. Keep limits secondary until they affect the next action. Label stale readings and reset times.
3. Before connection show what changes, what ROQA can see and how to disconnect. After removal verify unrelated tool changes remain intact. Hide inactive integrations from first use but keep them searchable.

**Check:** establish capabilities per provider, not assumed parity. **Test:** two projects ask at once, one expires and the other finishes elsewhere. Require zero wrong-project actions and a clear path back. Use harmless sample requests.

## 14. Settings and ownership · Make changes easy to find and undo

**Today:** the captured sidebar contains twelve destinations, including Agents and Limits. Search, live changes, backup review, import undo and verified updates are strengths. A task like “stop showing this during calls” may span categories.

1. **Test a task-based index, not a wholesale rewrite.** Group existing routes under Desktop, Attention, Daily tools, Connections and Maintenance. Keep search global. Add “Change this” from the surface itself, landing on the correct row with Back to the starting point.
2. Extend undo to risky live changes. Show a session-only list of changed preferences with per-change restore. For shortcut conflicts, name the failed combination and let the user retry. Test contrast, text scaling, focus and mixed Arabic/English labels across modules.
3. Explain backup omissions before export. Before restarting for an update explain which temporary work will disappear without exposing it. Provide a visible route to restore Windows and disconnect integrations before removal.

**Check:** compare proposed grouping with current search and direct routes. **Test:** change one display, silence one category, undo only the first change and explain what a backup restores. If current grouping wins, keep it and ship only contextual links.

## What to test first

| Decision | Smallest useful experiment | Advance only if… |
|---|---|---|
| Is it safe to try? | Simulate hide, timeout and monitor loss before changing the live shell. | Everyone recovers without help. Any failure takes precedence over polish. |
| Is Shelf a reason to switch? | Compare Explorer, current Shelf and a labeled batch prototype, alternating order. | More people finish correctly or finish faster without new confusion about originals. |
| Which promise leads? | Compare neutral first use, file handoff and prayer-first demonstrations with relevant participants. | People repeat the promised action unprompted during a week of use. Prefer behavior over demo enthusiasm. |
| Does the notch earn attention? | Replay identical competing events under current and proposed rules. | People predict outcomes more accurately without missing requested actions or exposing private content. |
| Should the dock replace Windows? | Compare repeated switching against the taskbar and Alt+Tab. | ROQA improves the task for a specific cohort. Otherwise lead with coexistence. |

**Suggested study:** start with six Windows users split between taskbar keepers and customizers, including multi-monitor and keyboard-first users. Add four daily prayer-tool users and four multi-agent users for those branches; overlap is fine. Include assistive-technology users in access testing. These are qualitative discovery samples, not market estimates. Use test files and synthetic notices. Record success, time, wrong turns, recovery and the person's explanation. Don't collect clipboard contents, notification text or agent commands. Ask after a week: “What did you reach for when ROQA wasn't there?”

**Feasibility:** start with wording and scope indicators using existing state. Prototype shell recovery and attention rules separately: they need tests for unplug, full screen, overlapping events, cancellation and restart. Keep one source of truth per timer, device or prayer. Avoid new background monitoring for a glance. Defer a workspace engine, cloud clipboard, notification archive and more themes until the tests expose a need.

## Evidence and limits

Local review: [inventory](../README.md#features), [tabs](../src/tabs.rs), [files](../src/shelf.rs), [copied text](../src/clipboard_os.rs), [notices](../src/host/notices.rs). Saved captures: [Shelf](../cook/stills/r931/10-shelf-rest.png), [idle Media](../cook/stills/r931/10-media-rest.png), [Today](../cook/stills/r931/10-widgets-rest.png), [Timer](../cook/stills/r931/10-timer-rest.png), [Prayer](../cook/stills/r931/10-prayer-rest.png), [Weather](../cook/stills/r931/10-weather-rest.png), [Dock](../cook/stills/r932/42-floating-folder-popover.png), [Settings](../cook/stills/r941/70-settings-general.png). Images remain local.

Market references describe interaction patterns, not market share, satisfaction or demand for a ROQA feature.

1. [Microsoft: Windows taskbar](https://support.microsoft.com/en-us/windows/customize-the-taskbar-in-windows-0657a50f-0cc7-dbfd-ae6b-05020b195b07)
2. [Microsoft: PowerToys Workspaces](https://learn.microsoft.com/en-us/windows/powertoys/workspaces)
3. [Dropover](https://dropoverapp.com/)
4. [Microsoft: Focus in Windows](https://support.microsoft.com/en-us/windows/experience/focus-stay-on-task-without-distractions-in-windows)
5. [Raycast: Clipboard History](https://manual.raycast.com/clipboard-history)
6. [MAWAQIT: why mosque times differ](https://help.mawaqit.net/en/articles/9047426-why-are-prayer-times-different-from-one-mosque-to-another)
