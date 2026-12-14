# 13. Coding agents | Delegate, then intervene or resume

## 1. Verdict

The approval path is already safer than the audit thinks. It fails closed: edits, MCP tools, hidden characters and lines that do not fit all go back to the terminal. A second question never replaces the first, and late clicks do nothing.
The real gap is **which project**. Every question and status line says only "Claude", and the tracker keys agents by name, so two Claude sessions in two folders merge into one entry.
Most important change: **put the project folder name on the question and the status pill, and track each agent per project.** The hooks already receive `cwd`. ROQA just throws it away.

## 2. Audit claims checked

Static read of HEAD `db369f1` plus the uncommitted edits in the shared checkout. Nothing was built or run.

| Claim | Finding | Evidence |
|---|---|---|
| Several integrations report status | VERIFIED. Seven agents (Claude Code, Codex, Gemini CLI, Antigravity, Cursor, Copilot CLI, opencode), each wired through its own documented hook mechanism. | `src/agent_hooks.rs:334-411` |
| Some expose usage limits | VERIFIED. Claude, Codex and Antigravity have 5 h and weekly bars in a dock popup. | `src/limits.rs:29`, `:768-789` |
| Claude Code can request approval | VERIFIED. This is Claude-only (`Kind::Ask`, `roqa.exe agent ask claude`). Codex's `PermissionRequest` maps only to a "needs you" status. | `src/agent_hooks.rs:315-318`, `:345-356`, `:551-565` |
| "A compact Allow button is a poor substitute for understanding" | PARTLY WRONG. Allow shows only when the line is the whole of what it approves. Otherwise the question falls back to the terminal with a "needs you" pill: Edit/Write contents, MCP tools, unknown fields, bidi/hidden characters, whitespace runs, over 400 chars, or text that does not fit at any notch's DPI. | `src/agent_hooks.rs:583-634`, `src/agent.rs:394-397`, `src/host/notices.rs:274-281` |
| Show agent, project, action and consequence together | WRONG today (gap is real). The line is `"Claude: Bash: git push"`. The hook's `cwd` is never read. "Consequence" is only the command itself. | `src/host/notices.rs:251`, `src/agent_hooks.rs:583-605` |
| Never swap a request beneath a pointer | VERIFIED. An Ask is not a plain notice, so a busy row refuses it and the hook is told at once (`ipc::pass`). A press needs the painted identity, and press and release must land on the same button. | `src/power.rs:403-420`, `src/host/notices.rs:282-298`, `src/host/notch_clicks.rs:480-538` |
| Expired requests lose their actions | VERIFIED. The row holds `ASK_SECS` (30 s), the same as the hook's wait (hook timeout 40 s). A late click says "Too late. Answer in the terminal." | `src/agent.rs:53`, `:414-428`, `src/host/notch_clicks.rs:540-556` |
| Separate Needs you / Working / Finished | PARTLY. The three states exist, and the eyes show the latest needs/done, else working. But entries are keyed by agent name only (`retain(\|e\| e.name != name)`), so two sessions of one agent overwrite each other. Status hooks never read stdin. | `src/agent.rs:19-24`, `:131-167`, `src/main.rs:146-157` |
| Return to the right session, or a chooser | WRONG (absent). The status is a `Peek(Mark::Eyes)` pill; clicking it only clears the row. Nothing knows the terminal window. | `src/host/notices.rs:253-262` |
| Limits: label stale readings and reset times | VERIFIED already. The caption reads "as of 3:40 pm", or the age after 15 min, or "Failed, 2 h ago". Rows show "5h, resets 4:10 pm" / "Week, resets Mon 9:00 am", or "awaiting update" once the reset has passed. | `src/limits.rs:9`, `:689-749`, `:768-789` |
| Before connecting, show what changes | VERIFIED for single rows. The dialog shows the file path and the exact lines, keeps a backup, and re-plans after OK, writing only if nothing changed. GAP: **Add all** shows only labels, and it includes "Claude Code questions", the approval hook. | `src/settings_window.rs:820-870`, `:874-900` |
| Show what ROQA can see | WRONG (absent). No dialog says the tool name and command travel to ROQA in memory only. | `src/settings_window.rs:836-846` |
| After removal, unrelated hooks stay intact | VERIFIED. `strip` removes only lines whose command runs `roqa … agent <id>`, and tests cover merge and undo. | `src/agent_hooks.rs:252-291`, `:1008-1034` |
| Hide inactive integrations from first use | PARTLY. Rows for agents that are not installed are disabled but still listed. | `src/settings_window.rs:~800-817` |
| (Rule) Notifications never saved to disk | VERIFIED. `notify` and `ask` travel as `WM_COPYDATA` in memory. The spool holds only `name state` / `name 42%`. | `src/agent.rs:204-249`, `:266-276` |
| (Rule) Shared hook files: a later writer never replaces an earlier one | VERIFIED. Merge keeps the other hooks, a same-second second backup keeps the first, and a file ROQA cannot parse is left alone. | `src/agent_hooks.rs:233-246`, `:704-713`, `:741-756` |

Performance today fits priority 1. A hook is a separate short-lived `roqa.exe`. The UI thread reacts to the Agent event, and the tracker holds at most 8 entries and one deadline. The ask wait is in the hook process, not ROQA.

## 3. Market notes

- **ClaudeNotch / AgentPeek / Chimlo** (macOS notch): Allow, Deny and "Always allow" or "Allow for session" from the notch. AgentPeek hands the rule back to Claude Code's own settings ([ClaudeNotch](https://rawsun007.github.io/claude-notch/), [AgentPeek](https://www.producthunt.com/posts/agentpeek-2), [Chimlo](https://producthunt.com/products/chimlo-agents-in-your-macbook-notch)). Lesson: rivals compete on approval speed. ROQA's edge is refusing to approve what it cannot show whole. Keep that and do not add "Always allow".
- **Vibe Notch** (macOS): live per-session monitoring through hooks in `~/.claude/hooks/` ([docs](https://docsearch.algolia.com/mcp/docs/repo/farouqaldori/vibe-notch)). Lesson: sessions, not agents, are the unit people track.
- **Bezel** (beta, MIT): refuses to merge while another notch companion's Claude hooks are present ([page](https://download.plaud.ai/boxed-dev/bezel)). Lesson: rival apps really do collide in hook files. ROQA's merge plus own-lines-only undo is the better behaviour and worth saying in the dialog.
- **Pushary Isle** (paid, $9.99/mo): wires Claude Code, Codex, Cursor, Gemini CLI, VS Code and OpenCode ([page](https://pushary.com/ar/mac-notch-app)). Lesson: broad provider coverage is table stakes, and ROQA already has it on Windows, where these apps do not run.
- **Hook input:** community references agree that `PermissionRequest` and other Claude hook payloads carry `session_id` and `cwd` ([schema notes](https://pablolion.github.io/claude-hookwatch/reference/hook-stdin-schema.html), [official hooks](https://code.claude.com/docs/en/hooks)). Copilot CLI hooks also get a JSON payload ([GitHub docs](https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-hooks-reference)). UNVERIFIED per provider: confirm `cwd` for Codex, Gemini, Cursor and Antigravity before relying on it.

Where ROQA can be different: it is the only Windows-native one, it approves only what it can show whole, and it never touches another tool's hooks.

## 4. Ranked proposals

**1. Project name on questions and status, one entry per project. H / S / UI (copy) / ~+1.5 KB.**
- Ask: `permission_line` also reads `cwd` and returns its last folder name (cleaned the way `agent::clean` cleans names, then capped). The line becomes `"Claude in roqa: Bash: git push"`. It goes through the existing fit check, and if it does not fit, it goes to the terminal as today. If the folder name has hidden or bidi characters, treat the line as not whole.
- Status: `roqa.exe agent <name> <state>` reads stdin only when it is a pipe (`GetFileType == FILE_TYPE_PIPE`), so a console never blocks, capped at 64 KB like `ask`. It takes `cwd`'s folder name and writes `name state project` to the spool. Old two-word lines still parse.
- The tracker keys on (name, project): "Claude needs you in roqa". Two projects stop overwriting each other, and the existing MAX of 8 still bounds the list.
- Touches: `src/agent_hooks.rs` (`permission_line`), `src/agent.rs` (`parse`, `write`, `Agents::set`, `text`, tests), `src/main.rs:146-157`, `src/host/notices.rs:247-262`. Perf: stdin is read in the hook process, and the UI thread cost does not change. Opencode's plugin can pass `event.properties` cwd later. Skip it for now.

**2. "Add all" never adds the approval hook. H / S / non-UI (+ dialog copy) / ~+100 B.**
- Approval changes what an agent may do, while status hooks only report. `agent_add_all` filters out `id == "ask"`, so the Claude Code questions row must be added on its own. The dialog for that row adds one line: "ROQA sees the tool and command, in memory only."
- Touches: `src/settings_window.rs:874-900`, `:836-846`. Perf: none.

**3. Per-provider approval matrix, Codex next. M / M / non-UI / ~+1 KB.**
- Codex already hooks `PermissionRequest` (for status). If its hook can return a decision (UNVERIFIED), add a `Kind::Ask` entry for Codex using the same `permission_line` and fail-closed rules. Write the matrix of status, needs and approve per agent into README.
- Touches: `src/agent_hooks.rs` (spec, `mine`), `src/agent.rs::ask` (agent name no longer fixed to `claude`), README.

**4. Click "needs you" to bring the terminal forward. M / L / UI / ~+2 KB.**
- Walk the hook's parent processes and find a top-level window. This breaks for Windows Terminal: the shell's ancestor is not the WT window process, and tabs share one window. UNVERIFIED feasibility, so research it first. Without it, proposal 1's project name already answers "which one".
- Touches: `src/host/notch_clicks.rs`, a new parent-process lookup in the hook (never on the UI thread).

**5. Hide uninstalled agents' rows; search still finds them. L / S / UI / ~+200 B.** `src/settings_window.rs` refresh and `routes.rs`. A nice-to-have.

Cut from the audit: the session chooser (there is no session list to choose from, and proposal 1 covers the need). Also no "Always allow": it would save rules into the agent's own settings, a second write to a shared file, and it skips understanding.

## 5. First slice

Proposal 2, then proposal 1's ask half. Both are small and testable without live input.

Done when:
- `agent_add_all` never writes the `ask` spec. A unit test or a check over `AGENTS` proves the filter.
- `permission_line` on `{"cwd":"C:\\code\\roqa","tool_name":"Bash","tool_input":{"command":"git push"}}` gives `"… roqa …"` with `whole = true`. A `cwd` with `\u{202e}` gives `whole = false`. A missing `cwd` gives today's line.
- The existing `ask_fits` tests still pass. `verify.ps1` passes, with the exe delta reported.
- Live check on the second monitor: a harmless sample `PermissionRequest` piped into `roqa.exe agent ask claude` shows the project name, Deny answers, and a 31 s late click says "Too late".

Then the status half (stdin pipe read, `(name, project)` key) with tests: two projects asking at once yield two entries and two pills. The second queues behind the first, which is never replaced.

## 6. Design handoff

- **P1 copy** (`cook/design/agent-project.md`, mock stills of the pill and ask row at 96 and 144 DPI): the designer decides the wording ("Claude in roqa: …" vs "roqa · Claude: …"), the folder-name cap (suggest 16 chars, ellipsis in the middle), and what shows when the name plus command does not fit. The rule stays: no fit means no Allow. Voice: 7 words or fewer for the status line, no em dashes.
- **P2 copy:** one dialog sentence. Copy-only, so no stills needed.
- **P4** (if approved after research): click affordance on an Eyes pill without tooltips. The designer must decide whether the pill shows that it is clickable.
- **P5:** the Settings Agents card with uninstalled rows hidden, plus an empty state ("No coding agents found").

Do not re-plan notch spacing (`cook/design/spacing-system.md` owns it).

## 7. Owner decisions

1. Should "Add all" leave out the Allow/Deny questions hook, so you add that one on purpose? **Recommend yes.**
2. Should two projects of the same agent show separately ("Claude needs you in roqa")? **Recommend yes.**
3. Allow/Deny for Codex too, if Codex supports it? **Recommend yes, after checking Codex's hook docs.**
4. Clicking "needs you" to jump to the terminal: research first, it may not work with Windows Terminal tabs? **Recommend research only, build later.**
5. An "Always allow" button like rival apps? **Recommend no:** it writes into the agent's settings and skips reading the command.

## 8. Decision log (auto-decided)

- plan-ceo-review mode: took the recommended "selective expansion". Kept audit items 1 and 3 and cut the chooser from item 2. Fresh-eyes challenge: the audit's "poor substitute" framing is mostly already solved by fail-closed rules, so the gap is identity (project), not approval.
- plan-eng-review: chose reading stdin in the hook process over any resident-side lookup, so the UI thread does no extra work. Chose (name, project) keys over session ids, which are not readable to people and add nothing visible.
- plan-design-review: copy-only for the first slice. No new glyph, colour or motion. The accent stays on Deny (the primary) as today, `src/graphics.rs:1277`.
- Market research: standard web search only. Per-provider `cwd` availability is left UNVERIFIED rather than assumed.
- No src edits, builds or commits, per the brief.

## Owner answers (owner asleep, Chief auto-accepted 2026-12-14)
1 yes, 2 yes, 3 yes after checking Codex hook docs, 4 research only, 5 no. First slice (copy-only): name the project in questions and status, key by (name, project), Add all leaves out the questions hook.
