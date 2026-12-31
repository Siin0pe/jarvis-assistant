# ADR-0093: A function window calls its plugin's tools and gets one result per call; a read runs unseen, a change is a turn, and the HUD says when the data changed

- Status: Proposed
- Date: 2026-12-13
- Ticket: JAR-398
- Amends: [ADR-0089](ADR-0089-plugin-windows.md)

## Context

A plugin's window ([ADR-0089](ADR-0089-plugin-windows.md)) is a page in a sandboxed frame that speaks to the HUD by `postMessage`. Its calls, its reads included, each start a turn of the conversation: opening the reminders' window interrupts what Jarvis is saying and leaves « Lister les rappels » in the history. The page then follows the core's events to find its own call's result: it matches turns to its requests, waits for `tool.result`, then for `turn.ended`, and reads the list again after a change of its own. Each window would write that matching again. A change made by voice or a reminder that rings reaches no open window, and nothing bounds what a page waits for or lets it stop waiting.

## Decision

1. **One call, one answer.** The page sends `{ type: "call", id, tool, arguments, label }` and gets exactly one `{ type: "result", id, outcome, text }`: `outcome` is `done`, `failed`, `refused` or `cancelled`, `text` the text of the tool's result. The page never sees the core's events: the HUD (`function-window/host.ts`, `WindowHost`) matches turns and results once, for every window. The types are `FromPage` and `ToPage` in `host.ts`, `hello` carries the version of the contract (`WINDOW_API`, 1) and Jarvis's look, which the page answers with `{ type: "ready" }` ([ADR-0089](ADR-0089-plugin-windows.md)). After a resize, `{ type: "theme", theme }` gives the tokens' values alone, so the page draws nothing again and keeps its focus. And `crates/jarvis-shell/src/lib/function-window/page/jarvis-window.js` is the page's side, the one source copied into each plugin's declared window folder at packaging and before `dev`, `check` and `test` ([ADR-0110](ADR-0110-files-window-journal-and-open.md), `.github/scripts/plugins-bundle/window-script.mjs`).
2. **A read runs unseen.** `tool.run` asks the engine first to run the call unseen (`Engine::run_unseen`): when it is a running tool of that plugin and the permission gate would neither announce nor ask it (`PlanGate::unseen`: a tool its manifest marks `readOnly`, its paths canonicalized and judged as for any call, under its permission and the user's rules), it runs at once outside any turn, bounded at 30 s like a turn's call (`TOOL_TIMEOUT`), and the answer is its result (`CommandOutcome::ToolAnswered`). No plan, no card, no history, no model, and no turn interrupted. A read the gate would show, under the user's « Demander », runs in a turn like a change, so the user sees it.
3. **A change is a turn.** Any other call starts a turn (`UserInput::Action`), announced and validated by the gate, kept in the history; the HUD answers the page when the turn ends, with its call's result, `failed` for a turn that ended without one, `cancelled` for one interrupted. The core starts the turn, then answers, so the HUD keeps the end of a turn not yet named while a call waits (64 turns at most).
4. **Changes are pushed.** The HUD sends the page `{ type: "changed" }` when a call of its plugin to a tool that is not `readOnly` succeeds, whoever asked it (the window, the voice, a notice's button), when its plugin shows a notice (a reminder that rings), and when its plugin starts running. The page reads its data again then, rather than after its own changes only.
5. **Cancel.** The page sends `{ type: "cancel", id }`: the HUD answers `cancelled` at once and drops the late answer; for a change, it interrupts the call's turn (`turn.interrupt` with its id), which the core accepts for a turn already ended. A read cannot be stopped in the core and ends within its 30 s.
6. **Bounded.** A window waits for 8 calls at most; past them, and for an id already waiting, a call is answered `refused`. A label stays under 120 characters and the arguments under 16 KiB.
7. **ADR-0089's security holds.** The page is still served by the shell with its own CSP, in a `sandbox="allow-scripts"` frame of an opaque origin; the HUD still refuses a tool its manifest does not list and sets the plugin's id itself; the engine still checks that the tool is a running tool of that plugin, for a read unseen as for a turn.

## Consequences

- `PROTOCOL_VERSION` is 43: `CommandOutcome` has `tool_answered`.
- A window opens without cutting Jarvis off or writing to the history, and shows a change made by voice.
- The page hears nothing of the conversation, its own calls' events included: what it knows of a call is its result.
- A notice's button or a popup's button that runs a `readOnly` tool gets its result as the answer and starts no turn.

## Not decided here

- A tool's structured result (MCP `structuredContent`) for a window: the reminders' window still reads `reminders.list`'s text.
- The page's side served by the shell, rather than copied in each plugin's folder.
