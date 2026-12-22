# ADR-0111: A connection's tools past a tenth of the context are named in an index and loaded on demand

- Status: Proposed
- Date: 2026-12-14
- Ticket: JAR-444

## Context

A connection brings every tool its server lists ([ADR-0102](ADR-0102-connections.md)). Linear's server lists 81. Their definitions take about 42,000 tokens, more than the 32,768 of the context, and llama-server answers a request past its context with an HTTP 400 (`exceed_context_size_error`): a connection that size sent whole fails every turn. The tools bench measures the model with the 39 tools the app offers, not with 120.

What the known clients do:

- **Claude Code** gives the model only the MCP tools' names. A search tool loads the full definitions on demand. In its automatic mode, it does this once the deferrable tools pass a threshold, announced at a tenth of the context.
- **Anthropic's API** has a tool search tool (`defer_loading`). Its documentation puts the drop in tool choice past 30 to 50 tools, and keeps the 3 to 5 most used tools loaded.
- **VS Code's Copilot Chat** accepts 128 tools at most per request. Past a threshold (`github.copilot.chat.virtualTools.threshold`), it groups tools into virtual tools the model expands.
- **llama.cpp** selects nothing: `llama-server` renders every tool it is sent into the chat template. A request past the context gets `exceed_context_size_error`, with `n_prompt_tokens` and `n_ctx`.

## Decision

1. **The request is bounded by the context, tools included.** Their definitions take half the prompt budget at most (`tools_share`, 12,000 of 24,000 estimated tokens, proposed). The core's tools always go, `connections.add` ([ADR-0105](ADR-0105-connection-proposed-by-the-model.md)) and `tools.load` among them, and count in that half. While the definitions pass that half, the owner with the largest ones, a plugin or a connection, waits for `tools.load` like the connections of point 3, and the log names it. Until JAR-495 such an owner was left out of the turn: with every plugin on, `jarvis.study` was shown active and could not be used.
2. **A request that still passes the context is never sent.** That happens when the system prompt, the current request and the turn's calls, which are never cut, outgrow it (`prompt::fits`). The same holds when llama-server refuses a request as past its context (`ChatError::ContextFull`). Either way the turn says in its language « C'est trop long pour moi. Raccourcis ta demande. » and fails, with the reason in `turn.ended`.
3. **Past a tenth of the context, the connections' tools are deferred.** When their definitions together take more than a tenth of the context (3,276 estimated tokens at 32,768, proposed, Claude Code's threshold), they leave the request. In their place the core offers `tools.load`, a core tool that only reads. Its description is their index: each tool's name and the first sentence of its description, cut at 80 bytes. When that index passes a tenth of the context, the names alone are listed; past that, as many names as fit, then the count of the others. The plugins' tools are deferred only when the half is passed (point 1). Measured on Qwen3.5-9B with `jarvis.study`, the largest: four study requests call its tools 21 times of 24 on demand, as many as whole, against 0 of 24 left out.
4. **`tools.load { tools: [names] }` gives the definitions for the rest of the turn.** The loop adds them to the request after the step, within the room the tools' half of the budget leaves, and a tenth of the context more kept for them alone (proposed): Jarvis's own plugins fill that half, and with Gmail linked no mail could be read (JAR-488). A tool that does not fit is named in the result. A deferred tool the model calls without loading it is not run. Its definition is loaded, and its result asks for the call again: the model then writes its arguments against the schema, and no card shows guessed arguments.
5. **A tool set to « Jamais » is never offered** (`PlanGate::never`, a `deny` rule on the whole tool, [ADR-0084](ADR-0084-tool-permission-set-by-the-user.md)): the gate would refuse every call of it.
6. **« Fonctions » warns past 40 tools.** A connection's page warns when more than 40 of its tools are not set to « Jamais » (proposed, inside the 30 to 50 of Anthropic's documentation): « 81 outils, c'est beaucoup pour Jarvis : mets « Jamais » sur ceux qui ne te servent pas. »

## Consequences

- The system prompt gains no line. The index rides in a tool's description, so the system prompt's 2,500 tokens ([numbers](../rules/numbers.md)) are kept, and the measured prompt is unchanged.
- A step that only loads tools adds one request to the turn. Per ENF-01, the first word comes later on a turn that uses a connection with many tools.
- What is loaded lasts for the turn. The next turn starts from the index again, so a long conversation does not pile up definitions.

## To measure

`scripts/s1-bench/deferred-bench.mjs` runs `linear-scenarios.json` against Qwen3.5-9B without thinking, with Linear's 81 tools. `MODE=deferred` sends them behind the index, `MODE=whole` sends them whole (it needs a context that holds them). The bench also runs requests aimed at the built-in tools, to show the index costs them nothing. The tenth of the context and the 40 tools of the warning stay proposed until it runs on the bench machine.

## Sources

- Claude Code, tool search: https://code.claude.com/docs/en/agent-sdk/tool-search
- Anthropic, tool search tool: https://platform.claude.com/docs/en/agents-and-tools/tool-use/tool-search-tool
- VS Code, tools in chat (128 tools, virtual tools): https://code.visualstudio.com/docs/copilot/chat/chat-tools
- llama.cpp, a prompt past the context is an HTTP 400 `exceed_context_size_error`: https://github.com/ggml-org/llama.cpp/pull/16486
