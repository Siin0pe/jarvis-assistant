# Core and model (JAR-5 to JAR-11)

## JAR-5 · LlamaServerManager

Built: see [ADR-0013](../decisions/ADR-0013-model-server-supervision.md). The leads below that remain open move to the S1 spike (JAR-41).

Sources: [llama-server README](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md), [llama.cpp function calling](https://github.com/ggml-org/llama.cpp/blob/master/docs/function-calling.md).

- Confirmed: OpenAI-compatible `/v1/chat/completions` with `tools` → `tool_calls`, through the Jinja chat template. `--jinja` is on by default.
- Confirmed: `--ctx-size` defaults to `0`, meaning "from the model". The spec sets 32,768 explicitly: keep it explicit per profile to control VRAM.
- Confirmed: `parallel_tool_calls` is off by default and enabled per request.
- Confirmed: `--reasoning-format` controls how thinking tags are extracted.
- Caution: The docs warn that extreme KV-cache quantization (for example `-ctk q4_0`) can substantially degrade tool calling. The spec uses `q8_0`. Nothing is documented about weight quantization.
- To prototype: **Qwen3 tool calls.** The documented native formats include Hermes 2/3 and Qwen 2.5 (incl. Coder); Qwen3 was not listed when checked. The spec's model is Qwen3.8-27B: the L0 spike S1 must confirm its tool calls parse correctly.
- To prototype: **Q3_K_M vs Q4_K_M** reliability on tool calls: spike S1 (spec risk table).
- To prototype: **Profile for GPUs under 16 GB**: model to choose (spec open point).

## JAR-6 · AgentLoop

The chat client is built (JAR-44, `LlamaClient`). Checked in the [server README](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md) on 2026-12-03:

- Confirmed: Per-request `chat_template_kwargs` (for example `{"enable_thinking": false}`), `reasoning_effort` (`none` disables thinking), `parallel_tool_calls`.
- Confirmed: Images as `image_url` parts: remote URL, base64 or `data:image/...;base64` URI.
- Confirmed: The response carries `usage` and `timings` (`predicted_per_second`, `prompt_n`, `cache_n`); thinking comes back in `reasoning_content`.
- Confirmed: Errors use the OpenAI shape, for example `{"error": {"code": 401, "message": "Invalid API Key", "type": "authentication_error"}}`; the key goes in `Authorization: Bearer`.
- Confirmed: The stream may carry SSE comment pings (`sse_ping_interval`): skip lines that start with `:`.
- To prototype: **Streaming of `tool_calls` deltas** is not documented for llama-server: the client follows OpenAI's chunk format (`index`, `id`, `function.name`, `function.arguments` pieces). The S1 spike (JAR-41) checks it, along with `finish_reason` (llama.cpp's function-calling doc shows `"tool"` in an example, OpenAI says `"tool_calls"`; both are accepted).
- To prototype: **Qwen3 is not among the native tool-call formats** of the function-calling doc: it falls back to the generic format. S1 measures how reliable that is.
- To prototype: Tool names with a dot (`files.delete`): OpenAI restricts function names to letters, digits, `_` and `-`; whether llama-server's templates accept dots is to check in S1. The loop (JAR-46) can map names if needed.
- To prototype: Whether llama-server stops generating when the client closes the connection (interruption, < 200 ms): to measure in S1 and JAR-47.
- To prototype: **System prompt size** (spec: ≤ 2,000 tokens): the loop's prompt is short, but the skills list grows with the plugins. Count it with llama-server's tokenizer (`/v1/chat/completions/input_tokens`) in S1. Since JAR-116 a unit test estimates the core's own text (the count is in `AGENTS.md`'s numbers table; it is an estimate for prose, not a bound); the skills and context plugins add are not bounded yet.
- To prototype: `TurnContext` does not say whether the voice output is on: the prompt always asks for spoken-style text (no Markdown, no abbreviations), which also reads well in the HUD. Revisit if written answers need formatting.
- To prototype: Behaviour when the model emits thinking with no answer and no tool call: the loop must handle it, even with thinking off by default.

## JAR-7 · ToolRegistry and PluginHost

- Confirmed: [`rmcp`](https://github.com/modelcontextprotocol/rust-sdk), official Rust MCP SDK: stdio (client and server), child process (client), streamable HTTP (client and server). Decision: [ADR-0004](../decisions/ADR-0004-built-in-plugins-as-mcp-servers.md).
- To prototype: Validate each call against the tool's declared `inputSchema` before calling the plugin. Candidate crate: [`jsonschema`](https://docs.rs/jsonschema) 0.64.1 (pre-1.0, Draft 2020-12). MSRV not checked.

## JAR-10 · MemoryStore

- Confirmed: [`sqlite-vec`](https://github.com/asg017/sqlite-vec): vector search in SQLite, Rust crate available. Caution: pre-v1, breaking changes expected.
- Confirmed: [`fastembed-rs`](https://github.com/Anush008/fastembed-rs) supports `intfloat/multilingual-e5-small` (French and English).
- To prototype: Lead: SQLite FTS5 + sqlite-vec, merged with Reciprocal Rank Fusion. Nothing to reuse as is: to prototype.

## JAR-11 · CLI over named pipe

- Confirmed: [`tokio::net::windows::named_pipe`](https://docs.rs/tokio/latest/tokio/net/windows/named_pipe/index.html), part of tokio.
