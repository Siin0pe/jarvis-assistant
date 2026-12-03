# Core and model (JAR-5 to JAR-11)

## JAR-5 · LlamaServerManager

Built: see [ADR-0013](../decisions/ADR-0013-model-server-supervision.md). The leads below that remain open move to the S1 spike (JAR-41).

Sources: [llama-server README](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md), [llama.cpp function calling](https://github.com/ggml-org/llama.cpp/blob/master/docs/function-calling.md).

- ✅ OpenAI-compatible `/v1/chat/completions` with `tools` → `tool_calls`, through the Jinja chat template. `--jinja` is on by default.
- ✅ `--ctx-size` defaults to `0`, meaning "from the model". The spec sets 32,768 explicitly: keep it explicit per profile to control VRAM.
- ✅ `parallel_tool_calls` is off by default and enabled per request.
- ✅ `--reasoning-format` controls how thinking tags are extracted.
- ⚠️ The docs warn that extreme KV-cache quantization (for example `-ctk q4_0`) can substantially degrade tool calling. The spec uses `q8_0`. Nothing is documented about weight quantization.
- 🧪 **Qwen3 tool calls.** The documented native formats include Hermes 2/3 and Qwen 2.5 (incl. Coder); Qwen3 was not listed when checked. The spec's model is Qwen3.8-27B: the L0 spike S1 must confirm its tool calls parse correctly.
- 🧪 **Q3_K_M vs Q4_K_M** reliability on tool calls: spike S1 (spec risk table).
- 🧪 **Profile for GPUs under 16 GB**: model to choose (spec open point).

## JAR-6 · AgentLoop

- 🧪 **Streaming of `tool_calls` deltas** is not documented for the chat endpoint. Test it first: the loop streams text and tool calls in the same response.
- 🧪 Behavior when the model emits thinking with no answer and no tool call: the loop must handle it, even with thinking off by default.

## JAR-7 · ToolRegistry and PluginHost

- ✅ [`rmcp`](https://github.com/modelcontextprotocol/rust-sdk), official Rust MCP SDK: stdio (client and server), child process (client), streamable HTTP (client and server). Decision: [ADR-0004](../decisions/ADR-0004-built-in-plugins-as-mcp-servers.md).
- 🧪 Validate each call against the tool's declared `inputSchema` before calling the plugin. Candidate crate: [`jsonschema`](https://docs.rs/jsonschema) 0.64.1 (pre-1.0, Draft 2020-12). MSRV not checked.

## JAR-10 · MemoryStore

- ✅ [`sqlite-vec`](https://github.com/asg017/sqlite-vec): vector search in SQLite, Rust crate available. ⚠️ Pre-v1, breaking changes expected.
- ✅ [`fastembed-rs`](https://github.com/Anush008/fastembed-rs) supports `intfloat/multilingual-e5-small` (French and English).
- 🧪 Lead: SQLite FTS5 + sqlite-vec, merged with Reciprocal Rank Fusion. Nothing to reuse as is: to prototype.

## JAR-11 · CLI over named pipe

- ✅ [`tokio::net::windows::named_pipe`](https://docs.rs/tokio/latest/tokio/net/windows/named_pipe/index.html), part of tokio.
