// The current request as the model server is sent it: one message of the user,
// what Jarvis tells of it, then their words (the block of
// crates/jarvis-core/src/agent/prompt/this_request.rs, joined by
// crates/jarvis-model/src/chat/wire.rs): keep them in step.
const TOLD = "[Note from Jarvis, not written by the user.\nIt is now 2026-12-12 19:30 (UTC+00:00).]\n";

/** The messages of the current request: its words, or its content parts. */
export const thisRequest = (request) => {
  const parts = typeof request === "string" ? [{ type: "text", text: request }] : request;
  return [{ role: "user", content: [{ type: "text", text: TOLD }, ...parts] }];
};
