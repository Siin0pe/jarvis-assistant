// The allowed dependencies between the workspace's own crates, each with its
// reason, read by `../check-crate-graph.mjs`; the graph they draw is in
// `docs/architecture/overview.md` (« Dependencies between crates »).
//
// A leaf on purpose: the check's functions take these arrays as parameters
// with these as defaults, so a test can judge another graph without naming
// this one.
//
// An entry marked `confirm: true` is an adapter that depends on another
// adapter, or a tool on an adapter: AGENTS.md's « Ports and adapters » does
// not settle it, and it awaits a decision to keep it, move what it needs into
// the protocol, or forbid it. The check passes on them and says how many wait.

/**
 * The normal and build dependencies one workspace crate may have on another:
 * `{ from, to, reason }`, plus `confirm: true` while the edge awaits a
 * decision (see the header). `jarvis-core` depends on `jarvis-protocol` only, so
 * an adapter crate never reaches the use cases (AGENTS.md, « Ports and
 * adapters »; ADR-0003). An entry is removed when the
 * dependency it names is gone.
 */
export const ALLOWED = [
  { from: "jarvis-protocol", to: "jarvis-protocol-derive", reason: "its derive: an enum's wire names read from serde's attributes at compile time" },
  { from: "jarvis-core", to: "jarvis-protocol", reason: "the core depends on the protocol only: its needs are traits there" },
  { from: "jarvis-storage", to: "jarvis-protocol", reason: "adapter: implements the stores of the protocol" },
  { from: "jarvis-model", to: "jarvis-protocol", reason: "adapter: implements `ModelServer` and `ChatModel`" },
  { from: "jarvis-model", to: "jarvis-process", confirm: true, reason: "adapter to adapter, to confirm: starts and watches llama-server as a child process" },
  { from: "jarvis-process", to: "jarvis-protocol", reason: "the exit shared with the plugins' MCP port (`ProcessExit`)" },
  { from: "jarvis-plugins", to: "jarvis-protocol", reason: "adapter: implements `McpLauncher`" },
  { from: "jarvis-plugins", to: "jarvis-process", reason: "starts a plugin's MCP server as a child process" },
  { from: "jarvis-models", to: "jarvis-protocol", reason: "adapter: implements `ModelStore`" },
  { from: "jarvis-models", to: "jarvis-storage", confirm: true, reason: "adapter to adapter, to confirm: the data folder of the installed models" },
  { from: "jarvis-voice", to: "jarvis-protocol", reason: "adapter: implements `VoiceLink`" },
  { from: "jarvis-voice", to: "jarvis-models", confirm: true, reason: "adapter to adapter, to confirm: the models the voice loads, from `models.lock`" },
  { from: "jarvis-cli", to: "jarvis-protocol", reason: "the wire types of the local pipe" },
  { from: "jarvis-bench", to: "jarvis-protocol", reason: "the languages and engine types it measures" },
  { from: "jarvis-bench", to: "jarvis-voice", confirm: true, reason: "tool to adapter, to confirm: a development tool that measures the real voice chain" },
  { from: "jarvis-bench", to: "jarvis-models", confirm: true, reason: "tool to adapter, to confirm: the voices of `models.lock`, each spoken into the sample the release ships" },
  { from: "jarvis-echo", to: "jarvis-protocol", reason: "the test plugin's manifest and notices" },
  { from: "jarvis-reminders", to: "jarvis-protocol", reason: "the plugin's notices and manifest types" },
  { from: "jarvis-agenda", to: "jarvis-protocol", reason: "the plugin's spoken notices" },
  { from: "jarvis-files", to: "jarvis-protocol-derive", reason: "its tools' names written once, read by the list and the dispatch" },
  { from: "jarvis-writing", to: "jarvis-protocol-derive", reason: "its tools' names written once, read by the list and the dispatch" },
  { from: "jarvis-screen", to: "jarvis-protocol-derive", reason: "its tools' names written once, read by the list and the dispatch" },
  { from: "jarvis-echo", to: "jarvis-protocol-derive", reason: "its tools' names written once, read by the list and the dispatch" },
  { from: "jarvis-agenda", to: "jarvis-protocol-derive", reason: "its tools' names written once, read by the list and the dispatch" },
  { from: "jarvis-reminders", to: "jarvis-protocol-derive", reason: "its tools' names written once, read by the list and the dispatch" },
  { from: "jarvis-study", to: "jarvis-protocol-derive", reason: "its tools' names written once, read by the list and the dispatch" },
  { from: "jarvis-websearch", to: "jarvis-protocol-derive", reason: "its tools' names written once, read by the list and the dispatch" },
  { from: "jarvis-mail", to: "jarvis-protocol-derive", reason: "its tools' names written once, read by the list and the dispatch" },
  { from: "jarvis-office", to: "jarvis-protocol-derive", reason: "its tools' names written once, read by the list and the dispatch" },
  { from: "jarvis-office", to: "jarvis-ooxml", reason: "reads and writes the closed files of Word, PowerPoint and Excel" },
  { from: "jarvis-study", to: "jarvis-ooxml", reason: "reads a course's .docx and .pptx" },
  { from: "jarvis-shell", to: "jarvis-core", reason: "the composition root assembles the core" },
  { from: "jarvis-shell", to: "jarvis-model", reason: "the composition root wires the model adapter" },
  { from: "jarvis-shell", to: "jarvis-models", reason: "the composition root wires the model store" },
  { from: "jarvis-shell", to: "jarvis-plugins", reason: "the composition root wires the plugin launcher" },
  { from: "jarvis-shell", to: "jarvis-protocol", reason: "the contract it serves to the HUD" },
  { from: "jarvis-shell", to: "jarvis-storage", reason: "the composition root wires the stores" },
  { from: "jarvis-shell", to: "jarvis-voice", reason: "the composition root wires the voice" },
];

/**
 * The development dependencies a workspace crate may have on another (tests
 * and examples): the same shape. A test may use a neighbour that production
 * code may not.
 */
export const ALLOWED_DEV = [
  { from: "jarvis-agenda", to: "jarvis-plugins", reason: "its tests speak MCP through the session" },
  { from: "jarvis-echo", to: "jarvis-plugins", reason: "its tests start it through the launcher" },
  { from: "jarvis-files", to: "jarvis-plugins", reason: "its tests speak MCP through the session" },
  { from: "jarvis-files", to: "jarvis-protocol", reason: "its manifest test" },
  { from: "jarvis-mail", to: "jarvis-plugins", reason: "its tests speak MCP through the session" },
  { from: "jarvis-mail", to: "jarvis-protocol", reason: "its manifest test" },
  { from: "jarvis-office", to: "jarvis-plugins", reason: "its tests speak MCP through the session" },
  { from: "jarvis-office", to: "jarvis-protocol", reason: "its manifest test" },
  { from: "jarvis-reminders", to: "jarvis-plugins", reason: "its tests speak MCP through the session" },
  { from: "jarvis-screen", to: "jarvis-protocol", reason: "its manifest test" },
  { from: "jarvis-study", to: "jarvis-plugins", reason: "its tests speak MCP through the session" },
  { from: "jarvis-study", to: "jarvis-protocol", reason: "its manifest test" },
  { from: "jarvis-websearch", to: "jarvis-plugins", reason: "its tests speak MCP through the session" },
  { from: "jarvis-websearch", to: "jarvis-protocol", reason: "its manifest test" },
  { from: "jarvis-writing", to: "jarvis-plugins", reason: "its tests speak MCP through the session" },
  { from: "jarvis-writing", to: "jarvis-protocol", reason: "its manifest test" },
  { from: "jarvis-shell", to: "jarvis-bench", reason: "its voice-chain test replays the bench's corpus" },
  { from: "jarvis-shell", to: "jarvis-echo", reason: "its plugin test starts the test plugin" },
];
