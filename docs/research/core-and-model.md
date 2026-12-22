# Core and model (JAR-5 to JAR-11)

## JAR-5 · LlamaServerManager

Built: see [ADR-0013](../decisions/ADR-0013-model-server-supervision.md). The leads below that remain open move to the S1 spike (JAR-41).

Sources: [llama-server README](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md), [llama.cpp function calling](https://github.com/ggml-org/llama.cpp/blob/master/docs/function-calling.md).

- Confirmed: OpenAI-compatible `/v1/chat/completions` with `tools` → `tool_calls`, through the Jinja chat template. `--jinja` is on by default.
- Confirmed: `--ctx-size` defaults to `0`, meaning "from the model". The spec sets 32,768 explicitly: keep it explicit per profile to control VRAM.
- Confirmed: `parallel_tool_calls` is off by default and enabled per request.
- Confirmed: `--reasoning-format` controls how thinking tags are extracted.
- Caution: The docs warn that extreme KV-cache quantization (for example `-ctk q4_0`) can substantially degrade tool calling. The spec uses `q8_0`. Nothing is documented about weight quantization.
- Confirmed: **Qwen3.5 tool calls parse** (S1 first slice, 2026-12-12: Qwen3.5-9B Q8_0 on llama.cpp b13098, the 12 GB profile, RTX 4070 Ti; JAR-41): the GGUF's template is Qwen's XML format (`<tool_call><function=…>`), and llama-server returns each call with valid JSON arguments. The 27B of the 16 GB profile is not measured yet.
- To prototype: **Q3_K_M vs Q4_K_M** reliability on tool calls: spike S1 (spec risk table).
- To prototype: **Profile for GPUs under 16 GB**: model to choose (spec open point).

## JAR-6 · AgentLoop

The chat client is built (JAR-44, `LlamaClient`). Checked in the [server README](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md) on 2026-12-03:

- Confirmed: Per-request `chat_template_kwargs` (for example `{"enable_thinking": false}`), `reasoning_effort` (`none` disables thinking), `parallel_tool_calls`.
- Confirmed: Images as `image_url` parts: remote URL, base64 or `data:image/...;base64` URI.
- Confirmed: The response carries `usage` and `timings` (`predicted_per_second`, `prompt_n`, `cache_n`); thinking comes back in `reasoning_content`.
- Confirmed: Errors use the OpenAI shape, for example `{"error": {"code": 401, "message": "Invalid API Key", "type": "authentication_error"}}`; the key goes in `Authorization: Bearer`.
- Confirmed: The stream may carry SSE comment pings (`sse_ping_interval`): skip lines that start with `:`.
- Confirmed: **`tool_calls` stream as deltas** in OpenAI's chunk format (35 chunks for one `reminders.create`), and `finish_reason` is `tool_calls` (S1 first slice, 2026-12-12: Qwen3.5-9B Q8_0 on llama.cpp b13098, the 12 GB profile, RTX 4070 Ti; JAR-41).
- Caution: **The system prompt decides whether the model calls its tools** (S1 first slice, 2026-12-12: Qwen3.5-9B Q8_0 on llama.cpp b13098, the 12 GB profile, RTX 4070 Ti; JAR-41). With thinking off, as the app sends it, « Your answers are read aloud… one or two short sentences… no Markdown, no lists… » made it answer in text: the right tool 3 times in 21, `listen.pause` never. Every other line removed in turn changed nothing; rewording that one, or moving it after the user's words, stayed between 0 and 9 out of 21. « You speak: keep answers brief. » calls the right tool 30 times in 35, at about 470 characters per answer (950 with no rule, 8 of 9 with Markdown). Thinking on calls the tools too, but its first token takes 1.2 to 3.6 s, past ENF-01. Qwen's non-thinking sampling (temperature 0.7, top_p 0.8, top_k 20, presence 1.5, [Unsloth](https://unsloth.ai/docs/models/qwen3.5)) did not help. JAR-317 applied the short rule; the HUD hides the marks.
- Confirmed: **Every tool, by its own scenarios** (S1 tools bench, 98 requests over the 39 tools the app offers, read from the plugins over MCP, 2026-12-12). With thinking off, the model knows the tool (its reasoning, read with thinking on: « Je dois appeler listen.pause ») but sometimes writes the intention as text and stops. Measured, first visible token or tool call: thinking off 92 % at 388 ms median; thinking on 97 % at 1,817 ms; thinking capped at 64 tokens 97 % at 1,335 ms, at 32 tokens 96 % at 1,208 ms (`thinking_budget_tokens`, a per-request field of llama-server b13098). Kept: thinking off, and an answer that claims an action with no call asked again once at 32 tokens: **98 % at 245 ms median, 310 ms 90th**, 3.5 % of the requests asked again. Descriptions that say when to call the tool raised the quiz answer from 1/6 to 5/6; « The model judges the answer » had made the model judge it itself. On the default profile, **Qwen3.5-9B Q4_K_M** (8 GB, 7.1 GB of video memory at 32k): 94 % at 170 ms median; most misses were false refusals (« Je ne peux pas déplacer un fichier PDF »), and asking those again too gives **96 % at 169 ms**. A rule on the tone in the system prompt costs tool calls too: #358's line took it to 92 % with a 90th percentile at 1,348 ms (55 second tries against 17), and a shortened one to 96 % at 866 ms; JAR-317 moved its failure wording into the error result instead.
- Confirmed: **A setting the description does not name is one the model says it cannot change**: `settings.set` named « your voice on or off » only, so « Est-ce que tu peux changer ta voix ? » got an answer and no call. Naming « the voice you speak with (voiceFr, voiceEn: an installed voice of settings.get) », and `settings.get`'s « installed voices and microphones » with « when the user asks what you can change », took `settings.set`'s scenarios from 16 to 18 of 18, the bench from 302 to 303 of 312 (97 %), the first token at 236 ms median against 241 (S1 tools bench, 3 runs, Qwen3.5-9B `Q4_K_M`, 2026-12-20; JAR-459).
- Confirmed: **The two tools of an Excel file cost no other tool** (`xlsx.read_file`, `xlsx.write_file`, beside `xlsx.read` and `xlsx.write` for an open workbook). Tools bench, 46 tools then 48: 12/12 on their four scenarios; 369/378 then 365/378 on the rest, the four failures on `reminders.cancel` and `listen.pause`, which 15 runs each showed to be chance (104/120 without, 106/120 with). First visible token median 174 → 188 ms (Qwen3.5-9B `Q4_K_M`, 2026-12-22; JAR-481).
- **The two tools of a PowerPoint file show no clear cost to the others** (`pptx.read_file`, `pptx.edit_file`, JAR-482). Tools bench, 50 tools, 2026-12-22, Qwen3.5-9B Q4_K_M: 12 of 12 on them, 385 of 402 in all, first token's median 192 ms. The five tools that missed more than with 48 tools were asked again, 204 requests each way: 161 right with the two tools, 167 without. The gap is within chance, and a small cost is not excluded.
- Confirmed: **The prompt names the user's connections, and forbids claiming another or describing an unnamed screen** (« Connections to online accounts (mail, agenda): none. Never say the user has a connection that is not listed. Never describe a screen, a card or a button that neither this prompt nor a tool result names. »), after the model told a user with no connection « vous avez déjà une connexion configurée » and described a card that never showed. Tools bench, same tool list both runs: 335/378 before and after; first visible token median 179 → 190 ms, 90th 236 → 257 ms (Qwen3.5-9B `Q4_K_M`, 2026-12-21; JAR-447).
- Confirmed: **A search the snippets do not answer is followed by a page read only if the descriptions say so**: « fais une recherche… le trading en ce moment » got the links and « je n'ai pas de données en temps réel ». With `websearch.search` and `websearch.read` naming « when the snippets do not hold the answer, call websearch.read on the most relevant result; never send the user to a site you can read », the after-tools bench's two search scenarios read the page 20 of 20 against 9 of 10, and the tools bench keeps `websearch.search` 9/9 and `websearch.read` 6/6 (Qwen3.5-9B `Q4_K_M`, 2026-12-21; JAR-469).
- Confirmed: Tool names with a dot (`reminders.create`, `ui.show`, `listen.pause`) come back exactly (S1 first slice, 2026-12-12: Qwen3.5-9B Q8_0 on llama.cpp b13098, the 12 GB profile, RTX 4070 Ti; JAR-41).
- Confirmed: llama-server stops generating when the client closes the connection: every slot is idle 32 ms after the abort (S1 first slice, 2026-12-12: Qwen3.5-9B Q8_0 on llama.cpp b13098, the 12 GB profile, RTX 4070 Ti; JAR-41).
- To prototype: **System prompt size** (spec: ≤ 2,000 tokens): the loop's prompt is short, but the skills list grows with the plugins. Measured (S1 first slice, 2026-12-12: Qwen3.5-9B Q8_0 on llama.cpp b13098, the 12 GB profile, RTX 4070 Ti; JAR-41): the core's prompt, 7 tools and « Bonjour. » make 1,137 prompt tokens. Since JAR-116 a unit test estimates the core's own text (the count is in `AGENTS.md`'s numbers table; it is an estimate for prose, not a bound); the skills and context plugins add are not bounded yet.
- `TurnContext` does not say whether the voice output is on. Since JAR-317 the prompt only asks for brief answers: the voice drops Markdown (`SpeechFilter`) and the HUD hides its marks (`shownWord`).
- To prototype: Behaviour when the model emits thinking with no answer and no tool call: the loop must handle it, even with thinking off by default.
- To prototype: **Streaming of `tool_calls` deltas** is not documented for llama-server: the client follows OpenAI's chunk format (`index`, `id`, `function.name`, `function.arguments` pieces). The S1 spike (JAR-41) checks it, along with `finish_reason` (llama.cpp's function-calling doc shows `"tool"` in an example, OpenAI says `"tool_calls"`; both are accepted).
- To prototype: **Qwen3 is not among the native tool-call formats** of the function-calling doc: it falls back to the generic format. S1 measures how reliable that is.
- To prototype: Tool names with a dot (`files.delete`): OpenAI restricts function names to letters, digits, `_` and `-`; whether llama-server's templates accept dots is to check in S1. The loop (JAR-46) can map names if needed.
- To prototype: Whether llama-server stops generating when the client closes the connection (interruption, < 200 ms): to measure in S1 and JAR-47.

## JAR-7 · ToolRegistry and PluginHost

- Confirmed: [`rmcp`](https://github.com/modelcontextprotocol/rust-sdk), official Rust MCP SDK: stdio (client and server), child process (client), streamable HTTP (client and server). Decision: [ADR-0004](../decisions/ADR-0004-built-in-plugins-as-mcp-servers.md).
- To prototype: Validate each call against the tool's declared `inputSchema` before calling the plugin. Candidate crate: [`jsonschema`](https://docs.rs/jsonschema) 0.64.1 (pre-1.0, Draft 2020-12). MSRV not checked.

## JAR-10 · MemoryStore

- Confirmed: [`sqlite-vec`](https://github.com/asg017/sqlite-vec): vector search in SQLite, Rust crate available. Caution: pre-v1, breaking changes expected.
- Confirmed: [`fastembed-rs`](https://github.com/Anush008/fastembed-rs) supports `intfloat/multilingual-e5-small` (French and English).
- To prototype: Lead: SQLite FTS5 + sqlite-vec, merged with Reciprocal Rank Fusion. Nothing to reuse as is: to prototype.

## JAR-11 · CLI over named pipe

- Confirmed: [`tokio::net::windows::named_pipe`](https://docs.rs/tokio/latest/tokio/net/windows/named_pipe/index.html), part of tokio.
