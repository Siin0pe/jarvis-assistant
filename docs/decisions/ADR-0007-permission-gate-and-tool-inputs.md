# ADR-0007: PermissionGate rules and tool input handling

- Status: Accepted; confirmation settings superseded by [ADR-0010](ADR-0010-announce-steps-and-validation-levels.md), then by [ADR-0084](ADR-0084-tool-permission-set-by-the-user.md): each tool has a permission the user sets, « always allow » covers the whole tool; the refusal of protected folders (point 1, « never bypassable ») superseded by [ADR-0028](ADR-0028-protected-folders-asked.md): asked every time, the data folder refused
- Date: 2026-12-03
- Tickets: JAR-2, JAR-7, JAR-8

## Context

Jarvis acts on the PC: it reads and writes files, drives Office, types into any application, sends mail. The model's output is untrusted (it reads mails, web pages and documents that may carry injected instructions), and so is the webview. The spec chooses a simple model for a personal tool on a trusted machine (§6.6).

## Decision

**PermissionGate: two rules** (spec §6.6), applied to every tool call:

1. A path inside a protected folder is **refused**. Default list: `C:\Windows`, `C:\Program Files`, `C:\Program Files (x86)`, `C:\ProgramData`, `%APPDATA%\Microsoft`, the user's `.ssh` folder, the Jarvis configuration folder. Editable in settings, except the Jarvis configuration folder.
2. A file deletion, a system command, sending a mail or inviting other people **asks for confirmation** on a card in the HUD. Confirmation can be turned off, or set to "always allow" per command.

Everything else runs without confirmation. File writes are backed up and can be undone instead.

**What can and cannot be turned off** (decided 2026-12-03):

- The protected-folder refusal is **never** bypassable. The list can be edited, but the Jarvis configuration folder cannot be removed from it.
- Confirmations are **on by default**.
- "Always allow" applies to one precise command (for example "delete in `Documents/Drafts`", "send to this address"), never to a whole category of actions.
- Turning all confirmations off is a separate, explicit setting that shows a warning.
- There is **no minimum set of actions that always asks**: once the user turns a confirmation off, it stays off. This risk is accepted: with confirmations off, an instruction injected through a mail or a web page can lead to a mail being sent without a card.

**Tool input handling**, so these rules cannot be bypassed:

1. **Parse at the boundary.** Tool arguments are deserialized into a typed struct before anything runs; a missing or mistyped field rejects the call.
2. **Reject unknown fields** with `#[serde(deny_unknown_fields)]` on argument structs (not compatible with `#[serde(flatten)]`).
3. **Canonicalize paths before the protected-folder check**, so `..` segments, links or alternate spellings cannot reach a protected folder.
4. **Check the meaning**, not only the shape: valid email addresses, size limits on strings and lists.
5. **What is approved is what runs.** The confirmation card shows the parsed arguments, and execution uses that same value; arguments are never parsed again in between.
6. **The webview is not trusted.** Every Tauri command re-validates its input in Rust; TypeScript types do not exist at runtime.
7. **Model and tool data are rendered as text**, never through Svelte's `{@html}`. The strict CSP is a second line of defense.
8. `ToolCall.arguments` stays a `serde_json::Value` in the protocol. A tool whose card needs typed fields gets its own argument struct, added with that tool's ticket.

## Consequences

- Few interruptions for the user: the spec accepts fewer confirmations than the OWASP and MCP guidance in exchange for backups, undo and protected folders.
- No call can skip the gate: this is verified by a test (spec §6.2 acceptance criteria).
- Confirmation is the only defense against an injected "send this mail"-type action: while it is enabled for an action, no code path may skip it.

## Sources

- Project specification, §6.6.
- [serde container attributes](https://serde.rs/container-attrs.html): `deny_unknown_fields`, "not supported in combination with flatten".
- [Parse, don't validate](https://lexi-lambda.github.io/blog/2019/11/05/parse-don-t-validate/), A. King, 2019.
- [Tauri security](https://v2.tauri.app/security/): "Inspecting and strongly defining all data passed between boundaries is very important to prevent trust boundary violations."
- [Svelte `{@html}`](https://svelte.dev/docs/svelte/@html): "Never render unsanitized content."
- [OWASP Top 10 for LLM Applications 2025](https://genai.owasp.org/llm-top-10/): LLM01 Prompt Injection, [LLM05 Improper Output Handling](https://genai.owasp.org/llmrisk/llm052025-improper-output-handling/), [LLM06 Excessive Agency](https://genai.owasp.org/llmrisk/llm062025-excessive-agency/).
- [MCP specification, tools](https://modelcontextprotocol.io/specification/2025-06-18/server/tools): servers MUST "Validate all tool inputs".
