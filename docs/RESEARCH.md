# Technical research

Research done on 2026-12-02 and checked the same day against primary sources (official docs, repo READMEs, crate pages).
Anything not confirmed by a primary source is marked 🔍. Crates move fast: re-check when a ticket is picked up.

Legend: ✅ confirmed and recommended · 🔍 unverified or to test · ⚠️ watch out

---

## Reference projects

Only Handy is an established project. The others are early, single-author repos: useful to read, not to depend on.

| Project | Maturity | What is useful |
|---|---|---|
| [Handy](https://github.com/cjpais/Handy) | ~41k ⭐, MIT | Offline speech-to-text in Tauri 2. Rust does transcription, shortcuts (`rdev` fork) and paste. Uses its own crates (`transcribe-cpp`, `handy-recorder`, `earshot` for VAD), not whisper-rs/cpal directly. |
| [local-jarvis](https://github.com/Sycatle/local-jarvis) | 6 ⭐, alpha, MIT/Apache-2.0 | Closest concept: Rust workspace, wake on "Jarvis" (openWakeWord), Whisper, Qwen2.5, Kokoro TTS. Linux only (systemd + D-Bus). |
| [keel-desktop](https://github.com/olivermikkola/keel-desktop) | 1 ⭐, MIT | Tauri 2 + llama.cpp. `keel-core` crate: agent loop, tools, sessions, stdio MCP, staged diff approvals. Similar split to our `jarvis-core`. |
| [localwhisper](https://github.com/CYTE-LAB/localwhisper) | 3 ⭐, MIT | Tauri + whisper-rs + a llama.cpp binding in the same process. |
| [Fono](https://fono.page/) | GPL-3.0, repo not checked | Single binary with wake phrase, whisper.cpp, llama.cpp, TTS. macOS and Windows marked experimental. |

**Our choices (reasoning, not sourced)**
- llama-server as a **separate process** (JAR-5) rather than an in-process binding: a model crash does not take the core down, and the workspace does not compile C++.
- **Custom agent loop** (JAR-6) rather than `rig`: rig is pre-1.0 and we only need one backend.

---

## 00 · Foundation: best practices

**Applied in JAR-1**
- Virtual workspace, `resolver = "3"` (MSRV-aware resolution, default for edition 2024), dependencies and lints centralized via `workspace = true`.
- Clippy: `all` and `pedantic` at priority -1, a few hand-picked restriction lints (`unwrap_used`, `expect_used`, `dbg_macro`, `print_*`), relaxed in tests via `clippy.toml`. Rust: `missing_docs`, `unreachable_pub`, `missing_debug_implementations`.
- Every `#[allow]` carries a `reason = "..."`.
- Every crate starts with `//!` docs. Public functions get `# Errors` / `# Panics` / `# Examples` sections when relevant (Rust API Guidelines).
- Errors: `thiserror` in libraries, `anyhow` in binaries. Logging: `tracing` + `EnvFilter`.
- Tauri: explicit CSP (never `null`). Tauri appends its own nonces and hashes at compile time; `connect-src ipc: http://ipc.localhost` is the documented example. Capabilities are listed in `tauri.conf.json`: otherwise **every** file in `capabilities/` is enabled by default.
- `.gitattributes` (LF), `.editorconfig`, `rustfmt.toml`, `rust-toolchain.toml`, `Cargo.lock` committed (the workspace ships binaries).

**To do in JAR-3 (CI)**
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --locked`, `npm run check`, cache via `Swatinem/rust-cache`.
- `cargo-deny` (advisories, licenses, bans, sources).
- `cargo-nextest` once tests grow. It does not run doctests: keep `cargo test --doc`.
- A job checking the declared MSRV (1.92, set by `tauri` 2.13).
- Keep `tauri` (crate) and `@tauri-apps/api` / `@tauri-apps/cli` (npm) on the same minor version.
- Regenerate the TypeScript bindings (see JAR-2) and fail on `git diff --exit-code`.

### JAR-2 · Protocol types and TypeScript bindings
Goal: protocol types are written once in Rust (`jarvis-protocol`) and the HUD's TypeScript types are generated from them, so Rust and Svelte cannot drift apart.

**Options (versions on crates.io, 2026-12-03)**

| Crate | Version | Verdict |
|---|---|---|
| ✅ [`ts-rs`](https://github.com/Aleph-Alpha/ts-rs) | 12.0.1, stable | Chosen. Types only. |
| `specta` + `tauri-specta` | 2.0.0-rc.28 / rc.29 | Also types Tauri commands and events, but still release candidates. |
| `typeshare` | 1.0.x, stable | Needs a separate CLI step. |

**How ts-rs works** (from [docs.rs](https://docs.rs/ts-rs/latest/ts_rs/))
- `#[derive(TS)]` + `#[ts(export)]` on a type; `cargo test` writes the `.ts` files to `TS_RS_EXPORT_DIR` (default `./bindings`), or to `#[ts(export_to = "...")]` relative to it.
- `serde-compat` is on by default: `rename`, `rename_all`, `rename_all_fields`, `tag`, `content`, `untagged`, `skip`, `flatten`, `default` are respected. `skip_deserializing` is ignored (use `#[ts(skip)]`).
- MSRV 1.88, below our 1.92.
- No runtime cost: the TS types are erased at build, and the IPC still carries the same serde JSON. The benefit is correctness, not speed.
- Build cost: one extra proc macro to compile for `jarvis-protocol` (cached after the first build). The `.ts` files are written only by `cargo test`, not by the app build.
- Why it matters for the team: a new contributor does not need to know the whole codebase to stay in sync with the protocol. A changed Rust type shows up as `svelte-check` errors in the HUD.
- Limits: only data is typed (`invoke()` / `listen()` stay hand-written), files must be regenerated after a change (enforced in CI), and complex generics map poorly: keep protocol types plain.

**Tested on 2026-12-03** (throwaway crate: edition 2024, Rust 1.92, ts-rs 12, checked with our `tsc` 6.0.3 in strict mode with `verbatimModuleSyntax`)
- ✅ Imports between generated files are `import type { X } from "./X"`: compatible with `verbatimModuleSyntax`. `tsc` passes.
- ✅ The JSON produced by serde matches the generated types exactly.
- ✅ `#[serde(tag = "type")]` enums become discriminated unions (`{ "type": "transcript", ... } | ...`), which `switch` on `type` narrows in Svelte.
- ✅ Unit enums become string unions (`"idle" | "listening" | "paused"`). `Option<T>` becomes `T | null`, matching serde's `null`.
- ⚠️ `serde_json::Value` (tool arguments) does not compile without the `serde-json-impl` feature. With it, it maps to a generated `JsonValue` type.
- ⚠️ `u64` / `i64` / `i128` / `u128` map to `bigint` by default, but serde_json sends a JSON `number`: the types would be wrong at runtime. Set `TS_RS_LARGE_INT = "number"` (tested). Values above 2^53 lose precision in JS anyway: avoid them in the protocol.
- ⚠️ On a tagged enum, `rename_all` renames the variants only, not their fields (`is_final` stays `is_final`). This is serde's own behavior, faithfully mirrored. Add `rename_all_fields = "camelCase"` to get camelCase everywhere.

**Setup for JAR-2**
- `ts-rs = { version = "12", features = ["serde-json-impl"] }` in `jarvis-protocol`.
- `.cargo/config.toml` `[env]` so every machine and the CI generate the same output: `TS_RS_EXPORT_DIR` pointing to the HUD (e.g. `crates/jarvis-shell/src/lib/protocol`, with `relative = true`) and `TS_RS_LARGE_INT = "number"`.
- Commit the generated files. `invoke()` / `listen()` stay hand-written in one small module that uses the generated types.
- 🔍 `TS_RS_IMPORT_EXTENSION` exists for ESM import extensions; not needed with Vite's `bundler` resolution, not tested.

**Tool arguments**
- `ToolCall.arguments` stays a `serde_json::Value`: arguments depend on each tool, and MCP plugins bring their own schema.
- A built-in tool whose card needs typed fields (e.g. mail sending, JAR-30) gets its own args struct, exposed to the HUD as a variant of a tagged enum next to a `Generic { name, arguments }` variant. Added with that tool's ticket, without breaking the contract.

### Security rules for tool calls (JAR-2, JAR-7, JAR-8)
The model's output is untrusted input, and so is the webview. These rules apply from the first tool.

1. **Parse at the boundary.** Deserialize tool arguments into a typed struct before anything runs. A missing or mistyped field rejects the call. ([Parse, don't validate](https://lexi-lambda.github.io/blog/2019/11/05/parse-don-t-validate/), A. King, 2019)
2. **Reject unknown fields** with `#[serde(deny_unknown_fields)]` on argument structs, so injected extra fields fail instead of being silently dropped. ⚠️ Not supported together with `#[serde(flatten)]`. ([serde](https://serde.rs/container-attrs.html))
3. **Validate meaning, not only shape**: canonicalize and confine file paths to allowed folders (`jarvis.files`), validate email addresses, cap string and list sizes.
4. **Validate MCP plugin calls** against the plugin's declared `inputSchema` (JSON Schema) before calling it. Candidate crate: [`jsonschema`](https://docs.rs/jsonschema) 0.64.1 (pre-1.0, supports Draft 2020-12). 🔍 MSRV not checked.
5. **Human approval for sensitive actions.** The approval card shows the parsed arguments, and execution uses that same parsed value: never parse twice between approval and execution. The MCP spec says clients SHOULD "Show tool inputs to the user before calling the server" and "Prompt for user confirmation on sensitive operations". ([MCP tools](https://modelcontextprotocol.io/specification/2025-06-18/server/tools))
6. **Least privilege**: each tool and plugin gets only the permissions it needs. ([OWASP LLM06](https://genai.owasp.org/llmrisk/llm062025-excessive-agency/))
7. **The webview is not trusted either.** TypeScript types disappear at build time: every Tauri command re-validates its input in Rust. Tauri's own guidance: "Inspecting and strongly defining all data passed between boundaries is very important to prevent trust boundary violations." ([Tauri security](https://v2.tauri.app/security/))
8. **Render model and tool data as text.** Never pass it to Svelte's `{@html}` ("Never render unsanitized content", [Svelte docs](https://svelte.dev/docs/svelte/@html)). The strict CSP is a second line of defense, not a replacement.

These map to the [OWASP Top 10 for LLM Applications 2025](https://genai.owasp.org/llm-top-10/): LLM01 Prompt Injection, [LLM05 Improper Output Handling](https://genai.owasp.org/llmrisk/llm052025-improper-output-handling/) ("Treat the model as any other user, adopting a zero-trust approach") and LLM06 Excessive Agency ("require a human to approve high-impact actions before they are taken").

Sources: [rustdoc book](https://doc.rust-lang.org/rustdoc/write-documentation/what-to-include.html), [clippy configuration](https://doc.rust-lang.org/clippy/lint_configuration.html), [Tauri CSP](https://v2.tauri.app/security/csp/), [Tauri capabilities](https://v2.tauri.app/security/capabilities/)

---

## 03 · Frontend framework
- ✅ **Decision (2026-12-02): Svelte 5 on Vite**, in TypeScript. Our reasons: no virtual DOM, runes for state coming from Rust, built-in transitions and `spring`/`tweened`.
- The orb (JAR-19) and full-screen effects (JAR-18) are drawn in **Canvas 2D or WebGL**. Svelte only handles the surrounding UI.
- Tauri is framework-agnostic and recommends Vite ([Tauri frontend docs](https://v2.tauri.app/start/frontend/)).

---

## 01 · Core and agent engine

### JAR-5 · LlamaServerManager
Source: [server README](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md), [function-calling.md](https://github.com/ggml-org/llama.cpp/blob/master/docs/function-calling.md)
- ✅ OpenAI-compatible `/v1/chat/completions` with `tools` → `tool_calls`. Tool use goes through the Jinja chat template; `--jinja` is **enabled by default**.
- ✅ Native tool-call formats include Hermes 2/3 and Qwen 2.5 (incl. Coder). 🔍 Qwen3 is not listed: test before choosing it.
- ✅ `--ctx-size` default is `0` = taken from the model. Set it explicitly per profile to control RAM/VRAM.
- ✅ `parallel_tool_calls` is off by default, enabled per request.
- ⚠️ Extreme **KV cache** quantization (e.g. `-ctk q4_0`) can substantially degrade tool calling (per the docs). Nothing documented about weight quantization.
- ✅ `--reasoning-format` controls extraction of thinking tags.
- 🔍 Streaming of `tool_calls` is not documented: test it first, JAR-6 depends on it.

### JAR-7 · ToolRegistry and PluginHost
- ✅ [`rmcp`](https://github.com/modelcontextprotocol/rust-sdk): the official Rust MCP SDK. Transports: stdio (client and server), child process (client), streamable HTTP (client and server).

### JAR-10 · MemoryStore
- ✅ [`sqlite-vec`](https://github.com/asg017/sqlite-vec) (~8k ⭐, Rust crate available). ⚠️ Pre-v1, breaking changes expected.
- ✅ [`fastembed-rs`](https://github.com/Anush008/fastembed-rs) (~1k ⭐) supports `intfloat/multilingual-e5-small` (FR/EN).
- Lead: SQLite FTS5 + sqlite-vec, merged with Reciprocal Rank Fusion. No crate to reuse: write it ourselves.

### JAR-11 · CLI over named pipe
- ✅ `tokio::net::windows::named_pipe` (part of tokio).

---

## 02 · Voice and listening (JAR-12 to JAR-16)
Source: [`sherpa-onnx` on docs.rs](https://docs.rs/sherpa-onnx) (v2.0.3, official bindings, examples in `k2-fsa/sherpa-onnx/rust-api-examples`)
- ✅ Wake word: `KeywordSpotter`, example `keyword_spotter.rs`.
- ✅ VAD: Silero (`silero_vad_remove_silence.rs`).
- ✅ Speech recognition: streaming Zipformer, and offline SenseVoice, Parakeet, Whisper, Zipformer, Paraformer…
- ✅ TTS: **Piper examples exist in Rust** (`vits_tts_lexicon.rs`, `vits_tts_phonemize.rs`), plus Kokoro and others.
- ⚠️ Links statically by default and **downloads prebuilt libraries at build time** (needs network, or set `SHERPA_ONNX_LIB_DIR`). Matters for CI and offline builds.
- Alternative: [`sherpa-rs`](https://github.com/Limit-LAB/sherpa-rs) (community fork, has keyword spotting, VAD, TTS). 🔍 Maintenance not checked. Prefer the official crate.

---

## 04 · Workstation plugins

### JAR-24 · jarvis.websearch
- **Brave Search API**: prepaid credits, page says "Up to $20 in free calls every month". 🔍 Exact per-request price not verified. [brave.com/search/api](https://brave.com/search/api/)
- **Tavily**: 1,000 free API credits per month, no card. Official remote MCP server at `https://mcp.tavily.com/mcp/`. [docs.tavily.com](https://docs.tavily.com/)
- **SearXNG**: self-hosted, free, no SLA.
- Lead: one provider interface with a configurable key.

### JAR-25 · jarvis.screen
- ✅ [`xcap`](https://github.com/nashaofu/xcap): `monitor.capture_region(x, y, w, h)`, window capture on Windows 8.1+. Minimized windows are skipped. ⚠️ docs.rs fails to build recent versions: read the README.
- ⚠️ `Windows.Media.Ocr` is **only supported for apps with package identity (MSIX)** ([Microsoft](https://learn.microsoft.com/en-us/uwp/api/windows.media.ocr)). Our NSIS-installed Tauri app has none, so this is not a safe path.
- `oneocr-rs`: unofficial, relies on private DLLs copied from the Windows 11 Snipping Tool. Not for production. `win_ocr`: last release 2023.
- Lead: send the capture to a **vision model** on llama-server instead of OCR. 🔍 Model choice to test.

### JAR-26/27 · jarvis.office (COM)
- ✅ [`wincom`](https://docs.rs/wincom): thin `IDispatch` late-binding wrapper. `ComObject` is `!Send`/`!Sync` and every thread must call `CoInitialize`: use a dedicated STA thread.
- [`rs-word`](https://github.com/mwmi/rs-word): ⚠️ 0 ⭐, 4 commits, no license, **only tested on WPS, never on Microsoft Word**. Read it for ideas (STA worker, revisions API), do not depend on it.
- Track changes through the Word object model: `Document.TrackRevisions` and `Revisions`. 🔍 To test against real Word.

### JAR-28 · OOXML fallback (closed files)
- `calamine` to read Excel, `docx-rs` to write docx. 🔍 Not checked in this pass.
- [`ppt-rs`](https://docs.rs/crate/ppt-rs/latest): pure-Rust pptx, actively released, 54 ⭐ (not a port of python-pptx).
- [`ooxml`](https://github.com/pterror/ooxml): split into `ooxml-wml`/`-sml`/`-pml`, v0.1, 9 ⭐. Too early.

---

## 05 · Organization and study plugins

Scope: **personal use only** (personal mailboxes and calendars, no work/enterprise accounts).

### JAR-29/30 · jarvis.mail
- ✅ [`async-imap`](https://github.com/chatmail/async-imap) has a `gmail_oauth2` example (OAUTH2 login), which covers a personal Gmail account.
- 🔍 Personal Outlook.com accounts (IMAP login method) and `lettre` (SMTP sending) OAuth2 support: not checked.

### JAR-31 · jarvis.agenda
- Lead: a **local agenda** stored by Jarvis itself (SQLite), so it works with no account at all.
- 🔍 Sync with the user's personal calendar: not researched yet, to look at when the ticket starts.

---

## 06 · Distribution and updates (JAR-35 to JAR-37)
Sources: [Tauri updater](https://v2.tauri.app/plugin/updater/), [tauri-action](https://github.com/tauri-apps/tauri-action), [Tauri Windows signing](https://v2.tauri.app/distribute/sign/windows/)
- ✅ Updater keys via `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (environment variables, `.env` files do not work). `bundle.createUpdaterArtifacts: true` makes the bundler produce updater artifacts.
- ✅ `tauri-action` uploads the updater JSON (`uploadUpdaterJson`, default `true`). `updaterJsonPreferNsis` defaults to **`false`**: set it to `true` to point the updater at the NSIS installer.
- ✅ The documented workflow grants `permissions: contents: write` to `GITHUB_TOKEN`.
- ✅ **Windows code signing** (Authenticode, what SmartScreen checks) is separate from the updater signature. Documented options:
  - OV certificate (`certificateThumbprint`, `timestampUrl`);
  - **Azure Artifact Signing** (ex-Trusted Signing) with `artifact-signing-cli` through `signCommand`;
  - Azure Key Vault with `relic` through `signCommand`;
  - any tool through `signCommand`.
- ⚠️ "Since 2024, an EV Certificate no longer gives your app an immediate reputation with Microsoft SmartScreen." Signed or not, a new app may still get warnings until it builds reputation.
- Lead: ship early builds unsigned, then Azure Artifact Signing. 🔍 Check its price and eligibility for an individual.
