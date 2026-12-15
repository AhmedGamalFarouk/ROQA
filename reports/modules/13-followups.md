# Coding agent follow-ups | 15 December 2026

Checked vendor schemas and local versions. No live approvals, user messages or transcripts were collected.
ROQA's event list is in `src/agent_hooks.rs:334-389`. The findings below concern those events.

## 1. Can a click return to Claude Code?

Only sometimes. The [Claude hook input](https://code.claude.com/docs/en/hooks#common-input-fields) includes
`session_id`, `cwd`, `hook_event_name` and `transcript_path`. It promises no Claude process ID,
terminal window handle, tab or pane ID. The hook's own process ID identifies the helper.
Claude can change directories, and two sessions can share a folder. Neither folder nor session ID locates a window.

An attached classic console may expose a visible window. In Windows Terminal and editor terminals,
[GetConsoleWindow](https://learn.microsoft.com/en-us/windows/console/getconsolewindow) can return an invisible
message window. Focusing a host would still risk showing the wrong tab. Windows can also
[refuse a focus request](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setforegroundwindow).

**Next build** Keep project labels only. Jump remains research-only. If approved later, first test whether
the helper shares a visible classic console with the Claude process. Keep the session, window handle,
process IDs and start times in memory only. Recheck ownership and visibility on click before requesting focus.
On missing, stale or ambiguous evidence keep today's dismissal. Never guess by title, poll or use UI Automation.

## 2. Which status hooks identify the project?

These are shared input fields. Event-specific text is unnecessary for project labels.

- [Codex](https://developers.openai.com/codex/hooks/) sends `cwd`, `session_id`, `hook_event_name`,
  `transcript_path` (nullable), `model` and `permission_mode` for ROQA's events. Turn events add `turn_id`.
- [Gemini CLI](https://geminicli.com/docs/hooks/reference/#base-input-schema) sends `cwd`, `session_id`,
  `transcript_path`, `hook_event_name` and `timestamp`.
- [Cursor](https://cursor.com/docs/agent/hooks) has no guaranteed `cwd` on `beforeSubmitPrompt` or `stop`.
  It sends `workspace_roots[]`, `conversation_id`, `generation_id`, `hook_event_name`, `cursor_version`,
  `model`, optional `model_id` and `model_params`, nullable `user_email` and `transcript_path`.
  A shell event's directory does not establish the active root for these status events.
- [Antigravity CLI](https://antigravity.google/docs/hooks.md) sends `cwd` (empty without a workspace),
  `workspacePaths[]`, `conversationId`, `transcriptPath`, `artifactDirectoryPath`, `modelName`,
  `lastUserInput`, `hookEventName` and, since 1.5.22, `rootConversationId`. Installed version is 1.5.31.

**Next build** Read bounded input in the helper. Prefer a nonempty absolute `cwd`, else a single valid
workspace root. With none or several, show the agent alone. Key by agent and normalized full folder
in memory, display only its final name. Test missing fields, multiple roots and two folders named alike.

## 3. Can Codex take Allow and Deny?

Yes. Local `codex --version` returned 0.175.0 and `codex features list` showed hooks stable and enabled.
The [matching source](https://github.com/openai/codex/blob/rust-v0.175.0/codex-rs/hooks/src/events/permission_request.rs)
and [PermissionRequest reference](https://developers.openai.com/codex/hooks/#permissionrequest) confirm it.
Input adds `tool_name` and `tool_input`. Both Bash and patches can carry `command`. MCP sends arguments.
ROQA already prints the compatible Claude reply in `src/agent.rs:511-521`, with `hookSpecificOutput.hookEventName`
set to `PermissionRequest` and `decision.behavior` set to `allow` or `deny`. Any denial wins.
No decision leaves normal approval in place. Today Codex only signals “needs you” with a five-second timeout.

**Next build** Offer Codex questions separately, outside Add all. Avoid duplicate status and ask hooks.
Use Claude's 30-second wait and 40-second hook timeout. First test synthetic requests and a harmless local
approval. Only offer Allow for a fully visible Bash command with unambiguous scope. If network access,
escalation or other permissions cannot be distinguished, keep terminal approval. Pass through patches,
MCP, unknown inputs, busy rows and timeouts without a decision.

Reopens: none. Terminal jumping still needs owner approval.
