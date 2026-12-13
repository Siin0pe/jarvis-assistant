// The page's side of a function window's contract with Jarvis (ADR-0093):
// call one of its plugin's tools and get one result, cancel a call, hear
// Jarvis's language and look, and hear when the plugin's data may have
// changed. The HUD is the parent window, the only one the page speaks to.

/**
 * @typedef {"done" | "failed" | "refused" | "cancelled"} CallOutcome
 * @typedef {{ outcome: CallOutcome, text: string }} CallResult
 * @typedef {{ api: number, lang: string, theme: Record<string, string> }} Hello
 * @typedef {{ post: (message: unknown) => void,
 *   listen: (onmessage: (data: any) => void) => void }} Port
 * @typedef {{
 *   call: (tool: string, args: Record<string, unknown>, label: string) => { id: number, done: Promise<CallResult> },
 *   cancel: (id: number) => void,
 * }} Jarvis
 */

/** The version of the contract this file speaks. */
export const API = 1;

/**
 * Connects to Jarvis through `port`: `onhello` at load and at each change
 * of language or theme, `onchanged` when the plugin's data may have changed.
 * @param {Port} port
 * @param {{ onhello: (hello: Hello) => void, onchanged: () => void }} handlers
 * @returns {Jarvis}
 */
export function connect(port, { onhello, onchanged }) {
  let next = 1;
  /** @type {Map<number, (result: CallResult) => void>} */
  const waiting = new Map();
  port.listen((data) => {
    if (typeof data !== "object" || data === null) return;
    if (data.type === "hello") onhello(data);
    else if (data.type === "changed") onchanged();
    else if (data.type === "result") {
      const resolve = waiting.get(data.id);
      waiting.delete(data.id);
      resolve?.({ outcome: data.outcome, text: typeof data.text === "string" ? data.text : "" });
    }
  });
  return {
    call(tool, args, label) {
      const id = next++;
      /** @type {Promise<CallResult>} */
      const done = new Promise((resolve) => waiting.set(id, resolve));
      port.post({ type: "call", id, tool, arguments: args, label });
      return { id, done };
    },
    cancel(id) {
      port.post({ type: "cancel", id });
    },
  };
}

/**
 * The port to the HUD in its frame, `null` outside one.
 * @returns {Port | null}
 */
export function parentPort() {
  if (typeof window === "undefined" || window.parent === window) return null;
  return {
    post: (message) => window.parent.postMessage(message, "*"),
    listen: (onmessage) =>
      window.addEventListener("message", (event) => {
        if (event.source === window.parent) onmessage(event.data);
      }),
  };
}
