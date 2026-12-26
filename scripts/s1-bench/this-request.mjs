// The current request as the core sends it: what Jarvis tells of it, then the
// user's words (crates/jarvis-core/src/agent/prompt/this_request.rs): keep the
// two in step.
const TOLD = "[It is now 2026-12-12 19:30 (UTC+00:00).]";

/** The messages of the current request. */
export const thisRequest = (text) => [
  { role: "assistant", content: TOLD },
  { role: "user", content: text },
];
