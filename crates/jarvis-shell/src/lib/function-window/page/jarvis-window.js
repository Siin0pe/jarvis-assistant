// The page's side of a function window's contract with Jarvis (ADR-0237):
// call one of its plugin's tools and get one result, cancel a call, hear
// Jarvis's language and take its look, hear when the plugin's data may
// have changed, and open a place of the HUD on the user's click. It also
// tells the HUD its content's height, which the window follows, and asks it
// to close on Escape. The HUD is the parent window, the only one the page
// speaks to.
//
// This is the one source; `.github/scripts/plugins-bundle/window-script.mjs`
// copies it into each plugin's window folder, where git ignores the copy.

/**
 * @typedef {"done" | "failed" | "refused" | "cancelled"} CallOutcome
 * @typedef {{ outcome: CallOutcome, text: string }} CallResult
 * @typedef {{ family: string, weight: number, data: ArrayBuffer }} PageFont
 * @typedef {{ api: number, lang: string, theme: Record<string, string>,
 *   colorScheme: string, style: string, fonts: PageFont[] }} Hello
 * @typedef {{ post: (message: unknown) => void,
 *   listen: (onmessage: (data: any) => void) => void }} Port
 * @typedef {{
 *   call: (tool: string, args: Record<string, unknown>, label: string) => { id: number, done: Promise<CallResult> },
 *   cancel: (id: number) => void,
 *   open: (place: "privacy") => void,
 * }} Jarvis
 */

/** The version of the contract this file speaks. */
export const API = 1;

const TEXT_FIELDS =
  'textarea, input:not([type]), input[type="text"], input[type="password"], input[type="search"], input[type="number"]';

/**
 * Connects `doc` to Jarvis through `port`: at load and at each change of
 * language or theme, `doc` takes Jarvis's look, `onhello` runs, and the HUD
 * hears `ready`, which shows the page's frame; `onchanged` runs when the
 * plugin's data may have changed. From the first `hello`, the HUD hears the
 * content's height at each change, and `close` on an Escape the page left
 * alone, outside a filled field.
 * @param {Port} port
 * @param {Document} doc
 * @param {{ onhello: (hello: Hello) => void, onchanged: () => void }} handlers
 * @returns {Jarvis}
 */
export function connect(port, doc, { onhello, onchanged }) {
  let next = 1;
  /** @type {Map<number, (result: CallResult) => void>} */
  const waiting = new Map();
  let watched = false;
  // The root is as high as its content, whatever the frame's height.
  const watchHeight = () => {
    const Observer = doc.defaultView?.ResizeObserver;
    if (watched || Observer === undefined) return;
    watched = true;
    new Observer(() => {
      port.post({ type: "height", height: Math.ceil(doc.documentElement.getBoundingClientRect().height) });
    }).observe(doc.documentElement);
  };
  // The HUD hears no key of the frame.
  doc.addEventListener("keydown", (event) => {
    // A held key would leave a field, then close the window with its draft.
    if (event.key !== "Escape" || event.repeat || event.defaultPrevented || event.isComposing) return;
    // From a filled field, the first press only leaves it, as in the HUD.
    const field = /** @type {Partial<HTMLInputElement>} */ (event.target);
    if (field.matches?.(TEXT_FIELDS) && field.value !== "") {
      event.preventDefault();
      field.blur?.();
      return;
    }
    port.post({ type: "close" });
  });
  port.listen((data) => {
    if (typeof data !== "object" || data === null) return;
    if (data.type === "hello") {
      takeLook(doc, data);
      onhello(data);
      port.post({ type: "ready" });
      watchHeight();
    }
    else if (data.type === "theme") takeLook(doc, data);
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
    // The HUD opens it only while the page's frame has the focus: call it
    // from a click.
    open(place) {
      port.post({ type: "open", place });
    },
  };
}

/**
 * Takes Jarvis's look on `doc`: its tokens on the root, its colour scheme
 * (the frame's: a root of another scheme turns the window's ground opaque),
 * its sheet in one `<style>`, and its fonts the first time.
 * @param {Document} doc
 * @param {Partial<Hello>} hello
 */
function takeLook(doc, hello) {
  const root = doc.documentElement;
  for (const [token, value] of Object.entries(hello.theme ?? {})) {
    if (token.startsWith("--")) root.style.setProperty(token, String(value));
  }
  if (typeof hello.colorScheme === "string") root.style.setProperty("color-scheme", hello.colorScheme);
  if (typeof hello.style !== "string") return;
  let sheet = doc.head.querySelector("style[data-jarvis-look]");
  if (sheet === null) {
    sheet = doc.createElement("style");
    sheet.setAttribute("data-jarvis-look", "");
    doc.head.append(sheet);
    addFonts(doc, hello.fonts ?? []);
  }
  sheet.textContent = hello.style;
}

/**
 * @param {Document} doc
 * @param {PageFont[]} fonts
 */
function addFonts(doc, fonts) {
  if (typeof FontFace === "undefined" || !Array.isArray(fonts)) return;
  for (const font of fonts) {
    try {
      doc.fonts.add(new FontFace(font.family, font.data, { weight: String(font.weight) }));
    } catch {
      // A font the page cannot read: the system's font stands in.
    }
  }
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
