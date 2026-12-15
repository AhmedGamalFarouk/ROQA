# Codex Allow and Deny

Status: spec, designer Opus 5.5 worker, 2026-12-15. Inputs: `reports/modules/13-coding-agents.md` (proposal 3), `reports/modules/13-followups.md` section 3, `cook/brand/BRAND.md`, `cook/design/spacing-system.md`, `src/agent.rs::ask`, `src/agent_hooks.rs` (`AGENTS`, `Kind::Ask`, `permission_line`, `in_add_all`), `src/host/notices.rs::show_ask`, `src/graphics.rs` (ask row), Codex source at tag `rust-v0.175.0`.
Stills: `cook/design/codex-allow-deny/` (drawn by `mocks.py` from the code's numbers at 2x; the Settings still edits r973's real capture). No live capture: a test run did not show the row in time, so nothing was kept.

**Reopens: owner decision 3 of 2026-12-14** ("Allow/Deny for Codex: yes, after checking Codex's hook docs"). The check is done, and it changes the answer. See "Build gate" below.

## What Codex really sends (read from source, not docs)

`codex-rs/core/src/tools/approvals.rs:189-258` and `tools/sandboxing.rs:144` at `rust-v0.175.0`:

| Codex approval | `tool_name` | `tool_input` |
|---|---|---|
| Run a command (sandboxed or escalated) | `Bash` | `{"command": "<string>", "description": "<model's justification>"}` (description optional) |
| Network access for a command | `Bash` | `{"command": "<string>", "description": "network-access <target>"}` |
| Patch | `apply_patch` | `{"command": "<the whole patch>"}` |
| MCP tool | `mcp__server__tool` | the tool's arguments |
| Typing into a running process | `write_stdin` | session, chars, `sandbox_permissions`, ... |
| Extra permissions | `request_permissions` | reason, permissions |

The command's `sandbox_permissions` and `additional_permissions` (whether it runs outside the sandbox, or with more access) are **not** in the Bash payload. A plain sandboxed run and a "run this outside the sandbox" escalation look identical. Network access is the same shape too, told apart only by a description the model can also write.

Reply: `{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"allow"|"deny","message":...}}}`, already printed by `agent::ask`. Empty output means no decision and Codex asks in the terminal. Any deny from any hook wins.

## Build gate (the decision this reopens)

The brief's rule is "Allow only for a fully visible Bash command with unambiguous scope". With 0.175.0 no Bash request has an unambiguous scope, so under that rule **Allow can never show today**. Every Codex question would pass through as "Codex needs you in roqa", which Codex's status hook already shows. Building now ships a hook that changes nothing visible.

Owner choice (one line):
1. **Hold the build until Codex sends the sandbox scope. Recommended.** Nothing ships; the status pill stays. The spec below is ready for that day.
2. Build the hook wiring now behind the same gate. Allow never shows until Codex adds a scope field. Not recommended: code and a Settings row with no visible effect.
3. Offer Allow anyway for Bash without "network-access", meaning "same as Yes in Codex's prompt", sandbox scope unseen. Not recommended: it breaks ROQA's one promise, approve only what you can see whole.

Rejected: a Deny-only row (a new look, and the brief says none). "Always allow" (owner decision 5: no).

## Surface: Claude's, unchanged

Codex uses the exact Ask row Claude uses (`Extra::Ask`, `show_ask`, `notice_ask`). No new look, glyph, colour or motion.

- `00-claude-question-today.png`: today's Claude question.
- `01-codex-question.png`: the same row for Codex, only once the gate opens.
- `02-codex-pass-through.png`: everything else. The existing Eyes peek pill, no buttons; the terminal asks.
- `03-settings-codex-questions.png`: one new Settings row under "Claude Code questions".

Geometry is the shared row's, owned by `cook/design/spacing-system.md`; nothing here is Codex-only:

| Part | Value (DIP) |
|---|---|
| Open panel | 360 wide, grows `NOTICE_ROOM` 16 + `ASK_ROOM` 14 while asking |
| Buttons | 64 x 28 capsules, radius 14, 12/600 labels |
| Order | Allow (quiet, ink at `SELECTED`) then **Deny** (Lamp, rightmost, the one primary) |
| Button gap | 8 (spacing-system; today 6, step 70 to 72 lands with that build, not this one) |
| Right inset | 16 from the body edge (`edge`) |
| Text | 16 in, ends 8 before Allow, two centred lines of 10.5 (`CAPTION`) |
| Settings row | 44 one-line row (spacing-system; 42 today), button 32 high |

## When Allow is offered (all must hold, else pass through)

Pass through = print nothing, exit 0, write the Needs state so the Eyes pill says "Codex needs you in roqa" (the existing `needs_you` path). Codex then asks in its terminal as usual.

1. `tool_name` is exactly `Bash`.
2. `tool_input` is an object; `command` is a non-empty string (an array passes through).
3. `description` is absent, null or a string, and does not start with `network-access` (trimmed, any case). Network passes through.
4. A Codex field states the command runs in its normal sandbox with no extra permissions. **0.175.0 has none, so this fails today.** When Codex adds one, allow exactly that key and check its value; never infer it.
5. No other key in `tool_input`.
6. The existing `permission_line` rules: no hidden or bidi characters, no newlines, tabs or space runs, at most 400 characters, `whole` with the project name, fits at every notch's DPI (`ask_fits_at`).
7. The existing row rules: the row is free (a busy row passes at once, never replaces), a notch is visible, ROQA is running.

Always pass through: `apply_patch`, `mcp__*`, `write_stdin`, `request_permissions`, any other tool name, unknown keys (`sandbox_permissions`, `additional_permissions`, `justification`, `workdir`, ...), timeouts, a click after 30 s.

Rules 1 to 5 are Codex-only (`question` takes the agent name). Claude's rules do not change.

## Hooks: one ROQA line per Codex event

- New spec `codex-ask`, label "Codex questions", file `.codex/hooks.json`, present `.codex`: one `PermissionRequest` group running `roqa.exe agent ask codex`, `"timeout": 40` (Codex counts seconds, like the status hook's 5). ROQA waits `ASK_SECS` 30; the 10 s margin stays.
- **No duplicate status and ask hooks.** Both would run at once on the same request: the status line's Needs pill could take the row first, and the question would then be refused. So adding Codex questions removes ROQA's `agent codex needs` `PermissionRequest` line in the same planned write; the ask hook writes Needs itself when it passes through. Undoing questions puts that line back only if the Codex status hook is added. Adding Codex status while questions are added leaves out `PermissionRequest`. The add dialog shows this change in its plan, like every other.
- `strip` must tell the two apart: undoing Codex status never removes `agent ask codex`, and undoing questions never removes the status lines.
- After adding, the existing notice applies to this row too: "Added. Trust it in Codex: /hooks." (the condition is `spec.id == "codex"` today; widen it to the file).

## Settings

- One row after "Claude Code questions": "Codex questions: detected / hook added", or "Codex questions. Not installed.", button "Add hook" / "Undo" (`refresh_agents` words, unchanged).
- Search caption: "Shows Codex questions." (matches "Shows Claude Code questions.").
- **Kept out of Add all**: `in_add_all` returns false for both question specs. Allow/Deny changes what an agent may do, so it is added on purpose, one row at a time.
- `refresh_agents` maps `i < 7` to `AGENT_BTN + i`, else `ASK_BTN`. A ninth spec needs its own id; 237 (`NOTIFS`) is taken, so pick a free one.

## Copy (all existing or 7 words or fewer, no exclamation marks, no em dashes)

| Where | Words |
|---|---|
| Question line | `Codex in roqa: Bash: cargo test --locked` (existing `who` format; agent text, no period) |
| Buttons | Allow, Deny |
| Deny message to Codex | `Denied from ROQA` (existing) |
| Pass through pill | `Codex needs you in roqa` (existing) |
| Late click | `Too late. Answer in the terminal.` (existing) |
| Settings row | `Codex questions` |
| Search caption | `Shows Codex questions.` |
| After adding | `Added. Trust it in Codex: /hooks.` (existing) |

## Tests for the implementer

Unit, no live input:
1. 0.175.0 shape `{"tool_name":"Bash","tool_input":{"command":"cargo test"}}` with a `cwd`: Codex passes through (rule 4). The same JSON for Claude still shows Allow.
2. `description` `"network-access https://x"` (and `"Network-Access x"`) passes through, even with a scope field fixture.
3. `apply_patch` with a one-line `command` passes through (tool, not shape).
4. `mcp__x__y`, `write_stdin`, `request_permissions` pass through.
5. Each extra key (`sandbox_permissions`, `additional_permissions`, `justification`, `workdir`) passes through; `command` as an array passes through.
6. With a synthetic scope field fixture that rule 4 accepts: the existing whole and fit checks still decide; the printed Allow and Deny JSON match the strings above.
7. Spec JSON: `PermissionRequest` runs `agent ask codex` with timeout 40; the status spec leaves out `PermissionRequest` while questions are added; add and undo in either order leave the other's lines and other tools' hooks intact; one backup per write, as today.
8. `in_add_all` is false for `ask` and `codex-ask`; the existing Claude tests pass unchanged.

Live, test monitor (`scripts\run.ps1 start -Test`), synthetic input piped to `roqa.exe agent ask codex`:
9. A pass through request shows "Codex needs you in roqa" and prints nothing.
10. A second request while the row is busy prints nothing at once; the first is not replaced.
11. A harmless real Codex approval in a scratch folder (`echo hi` under the `untrusted` policy): log only the `tool_input` key names to confirm the shape above. Never save the command text.
12. Once the gate can open: Allow runs the command, Deny stops it with the message, a 31 s late click says "Too late".

Report the exe byte delta, as AGENTS.md asks.
