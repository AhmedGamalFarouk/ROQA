# ROQA: read this first

ROQA is a notch, a dock and a small mascot, Nuqta, for Windows 11: one Rust program on Win32, Direct2D and DirectComposition, with no web parts. The owner is Ahmed (they/them), who does not read code.

This file wins over skills, `CLAUDE.md`, briefs and old comments, unless a brief quotes the owner. A date in brackets is the day the owner decided that line; ask before going against one. `CLAUDE.md` lists which skill fits which job.

## Answers to the owner

Short and plain: what changed, what is left, what they must decide. No code, no recaps, no detail they did not ask for (2026-11-18).

## Never

- Touch, delete or rebuild `.tools/` (the pinned Rust tools), or run rustup or `scripts\bootstrap.ps1`.
- Change the owner's real data in `%LOCALAPPDATA%\ROQA`.
- Test or take screenshots on the main monitor while there is a second one (2026-11-24).
- Overwrite the owner's design files: `design/ROQA/`, `design/ROQA-handoff.zip`, `design/notch/` and `%USERPROFILE%\Documents\ROQA Design`.
- Commit or delete `reports/` and `research_notes/`. They hold the owner's research and plans and are not in git.
- Commit screenshots of the owner's screen. Keep them in `artifacts/`, which git ignores.
- Force-push, rewrite pushed history, publish a release, or delete anything on GitHub.

## Git

- Work on `main` in this folder. No worktrees; branches and pull requests only through /ship and /land-and-deploy (2026-11-22).
- Several threads can share this folder. Commit only the files you changed (`git commit -- <paths>`), never `git add -A`.
- `main` may be pushed without asking once `verify.ps1` passes (2026-11-16). If the push is refused, run `git pull --rebase origin main` first.

## Commands (PowerShell, from this folder)

| To | Run |
| --- | --- |
| Use cargo, always this way | `scripts\cargo.ps1 <arguments>` |
| Run some tests | `scripts\cargo.ps1 test --locked <part of the name>` |
| Check everything | `scripts\verify.ps1` |
| Open or close the owner's ROQA | `scripts\run.ps1 start`, `scripts\run.ps1 quit` |
| Test live | `scripts\run.ps1 start -Test`, then `scripts\run.ps1 quit` |
| Get pictures without opening ROQA | `$env:ROQA_STILLS = '<existing folder>'; scripts\cargo.ps1 test --locked contrast_tests` |
| Prepare a version for people | `scripts\release.ps1 -Notes <file>` |
| See which pictures a change altered | `scripts\pictures.ps1 check`; `scripts\pictures.ps1 keep` once the look is right |

- `verify.ps1` checks formatting, lints, file sizes, all tests and a release build. It takes several minutes after a change, so run it in the background; logs go to `artifacts/verification`. If it fails in files you did not touch, another thread is probably mid-edit: wait and run it again.
- `start` builds first. `start -Test` uses the second monitor and a private copy of the settings, and refuses while ROQA is running: quit it first, and start the owner's again when you are done.
- A test shares Windows' own start-up entry, so never turn on Start with Windows there. Apps installed for one person show their letter there, not their picture: the private copy is why.
- The pictures are `.bmp` files of most notch pages in Classic, Light and high contrast, and of every Settings page. `dock_menu` in place of `contrast_tests` gives the menus. `pictures.ps1` draws them all and puts each changed one beside the kept one in `artifacts/pictures/changed`.
- `release.ps1` builds, signs and leaves a draft on GitHub that only the owner publishes. Raise the version in `Cargo.toml` first. The signing key is `%LOCALAPPDATA%\ROQA\keys\update-p256.key`: never commit, replace or delete it.
- There is one build, `target/release/roqa.exe`. Do not make other target folders. If the file is locked, quit ROQA, build, then start it again.
- After changing a dependency or a bundled font, run `scripts\third-party-notices.ps1`. `src/dhikr/seen.rs` is written by `scripts\adhkar-import.ps1`, and `assets/cities/` by a test (its `PROVENANCE.md` says how); do not edit them by hand.
- `baseline.ps1`, `measure-idle.ps1` and `recovery.ps1` take over the computer. Run them only when the owner asks.

## Done means

- `verify.ps1` passes, and you report how many bytes the exe grew or shrank. There is no size limit (2026-11-16).
- New logic has a test. For a bug: find the cause, write a test that fails, then fix it.
- You looked at any change that can be seen, in pictures or live.

## Code rules the checks cannot catch

Priorities, in order: light and fast, the smallest complete change, one consistent look.

- One UI thread, driven by events. Never wait or poll on it; use a short-lived worker. Nothing runs while ROQA is idle, and frames are drawn only while something moves. The one exception is System readings: off by default, every 2 seconds, only while the closed notch shows them (2026-12-05).
- All movement goes through `src/motion.rs`, so Settings' Animation speed works everywhere.
- Never assume the main monitor. Use the monitor of the ROQA window you are working on; the owner picks in Settings which monitors show ROQA.
- Never save or log copied text, notifications, or which app uses the microphone or camera.
- Where several writers share one place (the notice row, backups, the agents' hook files), a later one never silently replaces an earlier one: queue, merge, or keep the first.
- Every popup is opened with the window it came from (`anchored::Owner`, or `dock` in `dock_menu::Spec`) and is listed in `interaction_owners` in `src/host/interactions.rs`, which keeps the dock and notch open under it. Never move Windows' own Win+X menu: it stops taking input.
- When drawing, combine your transform with the one already set; replacing it cancels hover growth and slides. Never cut a rounded shape with a window region: draw it.
- Quiet dhikr notices use `Mark::Beads`. `Mark::Notice` and `Mark::Prayer` show over full-screen apps.
- Rules and maths stay in plain modules with tests; the Windows side sits beside them in `*_os.rs`, as in `weather.rs` and `weather_os.rs`.
- Source files stay under 2,500 lines: split by job, as `src/host/` does. `host.rs` has its own ceiling in `verify.ps1`; raise it only when a feature needs it, and say so (2026-11-23).
- `clippy.toml` bans some calls and names the right way for each. A correct exception gets `#[expect(clippy::disallowed_methods, reason = "...")]` on the smallest spot.
- Dependencies are pinned to exact versions and must earn their size. `rust-glass` stays (2026-12-22).
- Rust work follows the `rust-best-practices` skill (2026-11-19). `.claude/skills` and `.agents/skills` hold the same files; change both.

## Finding your way

- `src/host.rs` holds `Desktop`, start-up and the message loop; each job has its own file in `src/host/`.
- `src/layout.rs` decides where things sit, `src/graphics.rs` draws them, `src/theme.rs` has the colours. `src/settings_window.rs` is Settings, `src/store.rs` saves, `src/companion.rs` is the mascot. Most have a folder of the same name with their parts.
- The biggest files run past 2,000 lines: search, then read only the part you need. `graft/src/<file>.md` lists the symbols of each source file.
- The `graft` command is not installed for agents (checked 2026-12-23), even though a start-up message says to use it.
- Comments and skills mention files under `cook/`, which was removed on purpose on 2026-12-17. `git show 8bb2944^:cook/<path>` still opens most of them. The code is right where they differ.
- `docs/` holds only review reports. No task needs the old ones.

## Design

- Pictures first. Anything new on screen, or a changed layout, starts as pictures in its own folder under `design/`. Build it after the owner says yes, and build what the pictures show (2026-11-23).
- Approved: the notch in `design/notch/`, with exact positions in its `kit.js` (2026-12-23). Tabs sit on top and never move; the open notch is 400 wide with a 24 margin and 8 gaps; a 40 row to read at y 52, a 36 row to press at y 104; pages grow downward only.
- Approved: every Settings page uses General's Glance layout (2026-12-22).
- Built: `design/two-dots/` (2026-12-23), merged into `main` on 2026-12-26. It keeps the notch's approved layout.
- Built: `design/one-place/` (2026-12-30), which wins where `design/notch/` differs. The closed notch keeps the time in its middle, with what is on at its left and what comes next at its right. Each tab has its name under it. The notch opens on Now, which replaced Today and cannot be switched off, or on Media while a song plays (2026-12-31). The dock's apps keep the middle of the bar, one status button (Wi-Fi, sound, battery) opens the Command center, and Hide dock is in the dock's menus.
- Approved: `design/ease/` (2026-12-24), built: a new person's first minutes, the city box, changeable shortcuts, a menu for each dock button, any timer length, help, and where Settings rows sit. One change since (2026-12-26): a new install keeps the Windows taskbar and asks once on the notice row whether to hide it; no answer keeps it, and saved settings keep their choice. Problem reports go to GitHub only until the owner gives an email address.
- Built: `design/file-drag/` (2026-12-31), what each place does with a dragged file. A file resting on an app with several windows opens their previews; resting on one brings that window forward. A drive gets a copy, a pinned folder the file itself. What comes from a browser is saved in Downloads.
- Do not build from `design/ROQA/`: it is an earlier direction.
- FigCraft (the `figcraft` tools) can read the owner's design files and saves only inside `design/`.

The look:

- Capsules: the radius is half the height. The open notch has a 40 radius and its tiles 16. No sharp corners, no hairline boxes.
- One accent, Lamp: `#FFB454`, or `#A85400` on Light. Use it only for Nuqta's eyes and the name's two dots, whatever is on, selected or running, progress and levels, today, and the prayer sun. The one main button is ink, not Lamp. Water is blue, the one exception (2026-12-06). "Match Windows accent colour" in Settings replaces Lamp and is off by default.
- Outline icons with round ends, 1.75 thick, in `src/graphics/glyphs.rs`.
- Numbers of 11 DIPs and up are ROQA's own figures (`src/graphics/numerals.rs`). Text is Segoe UI Variable, only in the sizes listed in `src/graphics.rs`. Arabic uses the fonts in `assets/fonts`.
- Three curves in `src/motion.rs`: settle, pop and slide. The notch itself opens and closes on springs.
- The seven themes change surfaces and text colours only.
- Never purple gradients, glowing orbs or decorative particles.
- Words are warm and short: 7 words at most, sentence case, no exclamation marks, em dashes or emoji.

## Settled, do not raise or "fix"

- ROQA ignores Windows' Animation effects switch, and the dock and notch do not support Narrator (2026-11-19).
- The dock has no tooltips (2026-11-20).
- The tray icon's right-click menu is the plain Windows one, the only one in ROQA (2026-11-25).
- There is no licence yet, and the Prayer page does not always show the city (2026-12-22).
- No Store or installer work until the owner asks. The memory and CPU baseline comes last (2026-12-22).

## Several threads

When a job is split, the Chief is the thread that talks to the owner. It plans, briefs, reads reports and commits. Workers do one job each and commit only if their brief says so.

- Workers are new top-level T3 Code threads (2026-11-22) and start no helpers of their own. Read one worker's report before starting the next (2026-12-13); only a council's two reviewers run together.
- The owner names the model for each job. The brief names the skills to use.
- The Chief reads only the final report, then settles the thread. Anything longer goes in a file listed under EVIDENCE.

Brief, 15 lines at most:

```
Read AGENTS.md first. Role: implement | design | test | critic.
Task: <one paragraph: the result wanted>
Scope: <files or screens, and what not to touch>
Skills: <rust-best-practices for any Rust>
Done when: <things that can be checked>
Report: the format in AGENTS.md.
```

Report, 12 lines at most:

```
RESULT: done | partial | blocked
CHANGED: <files, or the commit>
VERIFY: verify.ps1 pass | fail | not run; exe <bytes>, <change>
EVIDENCE: <paths to pictures, logs or longer notes>
OPEN: <what is left, risks, decisions for the owner>
```

## Docs rule

- Delete a review report (`docs/council-*.md`) or scratch file once it is acted on or its point is written here. Check `git status` first, and remove a tracked one with `git rm` in the same commit.
- Never delete the owner's own notes, `reports/` or `research_notes/`.
- If your change makes this file wrong, fix it in the same commit. Keep it short, and leave out numbers that go stale.
