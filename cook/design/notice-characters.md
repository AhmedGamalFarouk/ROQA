# Notice characters

Mode: Operate. Mock: `notice-characters.svg` (illustrative 1.5x, Classic left, Light right, one frame each, not a live capture; the SVG was not rendered, open it once before building). Companion to `water-reminder.md`, which stays as designed. Brand and AGENTS.md hold: one clock, three curves (`settle`, `pop`, `slide`), no particles, no glow, no tooltips, frames only while animating.

## Idea

Water got a glass that fills. Every other notice gets the same treatment: its own small **character** (the notice's object, drawn big in the row), one signature move, and one voice line. The look is shared so they read as one family; only the glyph and the move differ.

## Shared look (every row)

- Same compact row as `water-reminder.md`: body 340 x 78, row `(10, 28, 320, 44)`, glyph `(20, 34, 32, 32)` (the 20-DIP outline icon drawn at 32 DIP, stroke 1.75, whole pixels, round caps, ink `p.glyph`), title 13/600 at x=62 y=46, one reading line 12/400 secondary ink at y=62, optional capsules right-aligned (radius 14, 28 high, secondary neutral, the one primary in Lamp).
- Character ink is neutral. Accent only where AGENTS.md already allows it: eyes (agents), the prayer sun, the one primary action. Water stays blue (water only).
- Title is the event, reading line is the detail, 7 words or fewer each, no exclamation, no em dash, no emoji.
- Each move plays once on arrival, on `settle` or `pop`, then the glyph freezes. No loops (the one exception is the Run cursor in 14, which only blinks while a progress report keeps arriving). `--fast` shortens through `Tween`.
- Hover, hold, click-dismiss, queue and full-screen rules are unchanged; the row is a replacement for the current glyph disc plus text, not a new notice kind.

## The cast

| # | Notice | Character | Move (once, on arrival) | Title / reading |
|---|---|---|---|---|
| 1 | App notification (Windows, `notify`) | Ring (bell) | Swings 12 degrees and back, `settle` | App name / the app's own line |
| 2 | Reminder | Tick (alarm clock) | Hand sweeps to the due time, the two ears wiggle, `pop` | "Reminder" / your label; capsule "Snooze 10 min" |
| 3 | Snoozed | Nap (moon) | Moon settles in from above, `slide` | "Snoozed" / "Back in 10 min" |
| 4 | Prayer | Dawn (sunrise) | Sun rises over the horizon line, `settle`; sun and ray in Lamp | "Time for Asr" / city and time |
| 5 | Timer or Focus done | Beat (stopwatch) | Ring empties, one `pop` at the end | "Focus done" / "Rest for 5 min" |
| 6 | Agent state (working, needs you, done) | Eyes | Look toward the terminal side; blink once on done, `settle` | "Claude needs you" / "Answer in the terminal" |
| 7 | Agent question | Eyes | Widen once, then rest, `pop`; Deny and Allow capsules | "Claude asks" / the command |
| 8 | Battery low or charging | Sip (battery) | One bar blinks; plugging in slides the bolt in, `slide` | "Battery at 15%" / "Plug in soon" |
| 9 | Drive connected | Dock-in (drive) | Slides in from the side, `slide`; Eject capsule | "Drive E: connected" / "Safe to open" |
| 10 | Speaker or mute | Hum (speaker) | Waves ripple outward once; muted draws the slash instead, `settle` | "Speaker connected" / "Volume 40%" |
| 11 | Caps Lock and key notes | Cap (arrow) | Hops up on, settles flat off, `pop` | "Caps Lock on" / one short hint |
| 12 | Rain soon | Drizzle (cloud) | Three drops fall once, no loop, `settle` | "Rain at 4 pm" / "Take a coat" |
| 13 | Update (offer, ready) | Fetch (arrow and tray) | Arrow dips into the tray; check replaces it when verified, `pop` | "Update ready" / "Restart to finish"; Later, Restart |
| 14 | Script progress | Run (terminal) | Cursor blinks while reports keep coming; bar below as today | "Build 42%" / "Running" |
| 15 | Plain notice or error | Oops (info dot) | Dot dips once, `settle` | The sentence / one short why |
| 16 | Water | Glass | As `water-reminder.md` | unchanged |

Character, move, title and reading are the whole spec per notice; no new copy beyond the reading lines shown in the mock (marked as examples where the text comes from the app).

## About "Claude" in agent notices

Check done (code, 2026-12-06): an agent's pill shows its hook id with a capital: "Claude", "Codex", "Gemini", "Antigravity", "Cursor", "Copilot", "Opencode". So the Claude Code hook already says "Claude needs you", "Claude is done", and each other agent says its own name; nothing says "Claude" for another agent.

Two small gaps to fix when this is built:
- The permission question (row 7) shows only the command ("Bash: git push"); it never names the agent. Add the title "Claude asks" (the question is Claude-only today).
- "Opencode" should read "opencode" like its own brand (`label`); the pill capitalizes the id instead. Use the agent's own short name, not `title(id)`.

## Files an implementer touches

`power.rs` (`Mark` gets Bell swing, Alarm, Moon, Sunrise, Stopwatch, Eyes where missing), `graphics/glyphs.rs` and `graphics/notice_footer.rs` (the 32-DIP glyph and each move on the shared notice tween), `layout.rs` (one row geometry for paint and hits, as water), `host/notices.rs` (titles and reading lines), `agent.rs` (`text`, `title`). No new timer, thread or curve.

## Acceptance

- Each of the 15 rows plays its move once, then draws no more frames; Classic and Light read; the other five themes change surface and ink only; text contrast at least 4.5:1.
- Long app names and 150 percent DPI do not clip title, reading or capsules.
- Second-monitor live check; `scripts\verify.ps1` passes; report the exe byte delta. Implementer reads `.agents/skills/rust-best-practices`.

Design-only delivery: no source edits.
