// The contract between a plugin's window and the core (ADR-0237): where its
// page is served, what it may ask, and what it hears. The page sits in a
// sandboxed frame of an opaque origin (`PluginFrame.svelte`) and talks only
// through `postMessage`: it takes the HUD's look and says so (`ready`),
// calls its own plugin's tools and gets one result per call, and hears when
// its plugin's data may have changed. Nothing else reaches it, and nothing
// else leaves it.

import type { Send } from "../bridge/send";
import type { KeySystem } from "../platform";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { EventEnvelope } from "../protocol/EventEnvelope";
import type { JsonValue } from "../protocol/serde_json/JsonValue";
import type { PluginInfo } from "../protocol/PluginInfo";
import type { PluginId } from "../protocol/PluginId";
import type { ToolPolicy } from "../protocol/ToolPolicy";
import type { ToolResult } from "../protocol/ToolResult";
import type { TurnStatus } from "../protocol/TurnStatus";
import sairaRegular from "@fontsource/saira/files/saira-latin-400-normal.woff2?inline";
import condensedMedium from "@fontsource/saira-condensed/files/saira-condensed-latin-500-normal.woff2?inline";
import condensedSemibold from "@fontsource/saira-condensed/files/saira-condensed-latin-600-normal.woff2?inline";
import KIT from "./kit.css?raw";
import { readsOnly } from "../tool-access";

/** The scheme the shell serves the pages under (`plugin_windows.rs`). */
const SCHEME = "jarvis-plugin";

/**
 * The address of `plugin`'s window page: its file under its plugin's id,
 * the page's folder being what the shell serves. WebView2 serves a custom
 * scheme as `http://<scheme>.localhost`; `null` for a plugin with no window.
 */
export function pageUrl(plugin: PluginInfo, system: KeySystem): string | null {
  const page = plugin.manifest.front?.window?.page;
  const file = page?.slice(page.lastIndexOf("/") + 1);
  if (file === undefined || file === "") return null;
  const path = `${encodeURIComponent(plugin.manifest.plugin.id)}/${encodeURIComponent(file)}`;
  return system === "windows" ? `http://${SCHEME}.localhost/${path}` : `${SCHEME}://localhost/${path}`;
}

/** The origin the page's messages come from: a sandboxed frame has none. */
export const PAGE_ORIGIN = "null";

/** The version of the messages below, sent in `hello`. */
export const WINDOW_API = 1;

/** What a page sends the HUD. */
export type FromPage =
  /** Run one of its plugin's tools; `label` is kept as the turn's request
   * when the call needs a turn. `id` is the page's own, given back. */
  | { type: "call"; id: number; tool: string; arguments?: { [key in string]: JsonValue }; label: string }
  /** Stop waiting for a call: its answer is `cancelled`, and a change still
   * running is interrupted. */
  | { type: "cancel"; id: number }
  /** The page took the look of the last `hello`: its frame shows. */
  | { type: "ready" }
  /** The height of the page's content, which the window follows. */
  | { type: "height"; height: number }
  /** Escape was pressed in the page: close its window. */
  | { type: "close" }
  /** Open a place of the HUD the page cannot show itself, on the user's
   * click: only those of `PLACES`. */
  | { type: "open"; place: Place };

/** The places of the HUD a page may open: the settings of the folders
 * Jarvis may reach (« Confidentialité »). */
export const PLACES = ["privacy"] as const;

/** A place of the HUD a page may open. */
export type Place = (typeof PLACES)[number];

/**
 * The place a page asks to open, or `null` for any other message, or a place
 * not in `PLACES`.
 */
export function placeOf(data: unknown): Place | null {
  if (typeof data !== "object" || data === null) return null;
  const message = data as { type?: unknown; place?: unknown };
  if (message.type !== "open") return null;
  return PLACES.find((place) => place === message.place) ?? null;
}

/**
 * Whether the page says it took the HUD's look (`ready`): its frame stays
 * hidden until then, so the page never shows without it.
 */
export function isReady(data: unknown): boolean {
  return typeof data === "object" && data !== null && (data as { type?: unknown }).type === "ready";
}

/** No page is this high: a larger height is not one. */
const MAX_HEIGHT = 100_000;

/** The height a page says its content has, or `null` for any other message. */
export function heightOf(data: unknown): number | null {
  if (typeof data !== "object" || data === null) return null;
  const { type, height } = data as { type?: unknown; height?: unknown };
  if (type !== "height" || typeof height !== "number") return null;
  return height > 0 && height <= MAX_HEIGHT ? height : null;
}

/** Whether the page asks for its window to close (`close`). */
export function isClose(data: unknown): boolean {
  return typeof data === "object" && data !== null && (data as { type?: unknown }).type === "close";
}

/** How a call ended, as the page reads it. */
export type CallOutcome =
  /** The tool did it. */
  | "done"
  /** The tool ran and failed, or the core could not run it. */
  | "failed"
  /** It never ran: not one of the plugin's tools, the user's « non », a rule. */
  | "refused"
  /** The page cancelled it, or another request interrupted its turn. */
  | "cancelled";

/** What the HUD tells the page. */
export type ToPage =
  /** The tokens' values alone, after a resize: the page does not draw its content again. */
  | { type: "theme"; theme: Record<string, string> }
  /** The HUD's language and look, at load and at each change of theme. */
  | ({ type: "hello"; api: number; lang: string } & Look)
  /** The answer to a `call`, once: the tool's text, empty when it gave none. */
  | { type: "result"; id: number; outcome: CallOutcome; text: string }
  /** The plugin's data may have changed, by the page, by voice or by the
   * plugin itself: what the page shows is read again. */
  | { type: "changed" };

/** A call a page asks for, once read. */
export interface CallRequest {
  id: number;
  tool: string;
  arguments: { [key in string]: JsonValue };
  label: string;
}

/** A page's message once read: a call, a cancel, or something refused,
 * with the id to answer when it had one. */
export type PageMessage =
  | { kind: "call"; request: CallRequest }
  | { kind: "cancel"; id: number }
  | { kind: "refused"; id: number | null };

/** Bounds of what a page may send: a label and a request are short. */
const MAX_LABEL = 120;
const MAX_ARGUMENTS = 16_384;

/**
 * A page's message, read: a `call` of one of `plugin`'s tools, with an
 * object of arguments and a label, both short; a `cancel`; anything else
 * refused. The tools are the manifest's (`[engine] tools`), the core
 * checking again that the plugin runs them.
 */
export function readMessage(plugin: PluginInfo, data: unknown): PageMessage {
  if (typeof data !== "object" || data === null) return { kind: "refused", id: null };
  const message = data as Record<string, unknown>;
  const id = typeof message.id === "number" && Number.isSafeInteger(message.id) ? message.id : null;
  if (id === null) return { kind: "refused", id: null };
  if (message.type === "cancel") return { kind: "cancel", id };
  if (message.type !== "call") return { kind: "refused", id };
  const { tool, label } = message;
  const args = message.arguments ?? {};
  if (typeof tool !== "string" || !ownTools(plugin).some((own) => own.name === tool)) return { kind: "refused", id };
  if (typeof label !== "string" || label.trim() === "" || label.length > MAX_LABEL) return { kind: "refused", id };
  if (typeof args !== "object" || args === null || Array.isArray(args)) return { kind: "refused", id };
  if (JSON.stringify(args).length > MAX_ARGUMENTS) return { kind: "refused", id };
  return { kind: "call", request: { id, tool, arguments: args as { [key in string]: JsonValue }, label } };
}

/** The tools `plugin` declares. */
function ownTools(plugin: PluginInfo): ToolPolicy[] {
  return plugin.manifest.engine?.tools ?? [];
}

/** The command a call becomes: the plugin's id set here, never by the page. */
export function runCommand(plugin: PluginId, request: CallRequest): Command {
  return {
    type: "tool.run",
    pluginId: plugin,
    tool: request.tool,
    arguments: request.arguments,
    label: request.label,
  };
}

/** A window's calls waiting for their answer, at most: a page reads a list
 * and makes one change at a time. Past it a call is refused. */
const MAX_PENDING = 8;

/** The ends of turns kept while a call waits for the core to name its turn:
 * a window's turn is one call. Past it the oldest goes. */
const MAX_HELD = 64;

/** What the HUD saw of a turn: its call's result, and how it ended. */
interface SeenTurn {
  result?: ToolResult;
  ended?: TurnStatus;
}

/** A call of the page, sent to the core. */
interface Pending {
  /** The turn the core started for it, once it answered. */
  turn?: string;
}

/**
 * The HUD's side of one window: reads the page's messages, runs its calls,
 * and answers each with one `result`; tells the page when its plugin's data
 * may have changed. Nothing else of the core reaches the page.
 *
 * A read the gate lets run unseen comes back as the core's answer. A call
 * that needs a turn is answered when its turn ends; the core starts the
 * turn, then answers, so the turn's end can come ahead of the answer that
 * names it, and is kept until then.
 */
export class WindowHost {
  readonly #pending = new Map<number, Pending>();
  /** The page's call each turn runs, by turn. */
  readonly #turns = new Map<string, number>();
  readonly #seen = new Map<string, SeenTurn>();
  /** The plugin's calls running, by call: their turn and whether they change. */
  readonly #calls = new Map<string, { turn: string | null; changes: boolean }>();
  #closed = false;

  constructor(
    readonly plugin: PluginInfo,
    readonly send: Send,
    readonly post: (message: ToPage) => void,
  ) {}

  /** A message of the page. */
  async onPage(data: unknown): Promise<void> {
    const message = readMessage(this.plugin, data);
    if (message.kind === "refused") {
      if (message.id !== null) this.#answer(message.id, "refused", "");
      return;
    }
    if (message.kind === "cancel") {
      await this.#cancel(message.id);
      return;
    }
    const { request } = message;
    if (this.#pending.has(request.id) || this.#pending.size >= MAX_PENDING) {
      this.#answer(request.id, "refused", "");
      return;
    }
    const pending: Pending = {};
    this.#pending.set(request.id, pending);
    let outcome: CommandOutcome | null = null;
    try {
      outcome = await this.send(runCommand(this.plugin.manifest.plugin.id, request));
    } catch (e: unknown) {
      console.warn("tool.run did not reach the core", e);
    }
    if (outcome?.status === "turn_started") {
      if (this.#pending.get(request.id) !== pending) {
        // Cancelled while the core started it.
        await this.#interrupt(outcome.turnId);
        return;
      }
      pending.turn = outcome.turnId;
      this.#turns.set(outcome.turnId, request.id);
      const seen = this.#seen.get(outcome.turnId);
      this.#seen.delete(outcome.turnId);
      if (seen?.ended !== undefined) this.#ended(outcome.turnId, seen.ended, seen.result);
      else if (seen?.result !== undefined) this.#seen.set(outcome.turnId, { result: seen.result });
      return;
    }
    if (this.#pending.get(request.id) !== pending) return;
    if (outcome?.status === "tool_answered") {
      this.#answer(request.id, outcome.result.outcome, textOf(outcome.result));
    } else if (outcome?.status === "rejected") {
      this.#answer(request.id, "refused", "");
    } else {
      this.#answer(request.id, "failed", "");
    }
  }

  /** An event of the core. */
  onEvent(envelope: EventEnvelope): void {
    const event = envelope.event;
    const turn = envelope.turnId;
    switch (event.type) {
      case "tool.call":
        if (event.call.pluginId === this.#id) {
          const changes = !ownTools(this.plugin).some((tool) => tool.name === event.call.tool && readsOnly(tool.effect));
          this.#calls.set(event.call.id, { turn, changes });
        }
        break;
      case "tool.result": {
        const call = this.#calls.get(event.result.callId);
        if (call === undefined) break;
        this.#calls.delete(event.result.callId);
        if (call.changes && event.result.outcome === "done") this.#changed();
        if (call.turn !== null) this.#see(call.turn).result = event.result;
        break;
      }
      case "turn.ended":
        if (turn === null) break;
        if (this.#turns.has(turn)) this.#ended(turn, event.status, this.#seen.get(turn)?.result);
        else if (this.#awaiting()) this.#see(turn).ended = event.status;
        else this.#seen.delete(turn);
        break;
      case "notice":
        if (event.notice.pluginId === this.#id) this.#changed();
        break;
      case "plugin.state":
        if (event.pluginId === this.#id && event.state.status === "running") this.#changed();
        break;
      default:
        break;
    }
  }

  /** The window closed: nothing more is posted. */
  close(): void {
    this.#closed = true;
    this.#pending.clear();
  }

  get #id(): PluginId {
    return this.plugin.manifest.plugin.id;
  }

  /** Whether a call waits for the core to name its turn. */
  #awaiting(): boolean {
    for (const pending of this.#pending.values()) if (pending.turn === undefined) return true;
    return false;
  }

  #see(turn: string): SeenTurn {
    let seen = this.#seen.get(turn);
    if (seen === undefined) {
      seen = {};
      this.#seen.set(turn, seen);
      if (this.#seen.size > MAX_HELD) this.#seen.delete(this.#seen.keys().next().value!);
    }
    return seen;
  }

  /** The page's call that `turn` ran ended: its answer. */
  #ended(turn: string, status: TurnStatus, result: ToolResult | undefined): void {
    const id = this.#turns.get(turn);
    this.#turns.delete(turn);
    this.#seen.delete(turn);
    if (id === undefined) return;
    if (result !== undefined) this.#answer(id, result.outcome, textOf(result));
    else this.#answer(id, status === "interrupted" ? "cancelled" : "failed", "");
  }

  async #cancel(id: number): Promise<void> {
    const pending = this.#pending.get(id);
    if (pending === undefined) return;
    this.#answer(id, "cancelled", "");
    if (pending.turn !== undefined) {
      this.#turns.delete(pending.turn);
      await this.#interrupt(pending.turn);
    }
  }

  /** Interrupts `turn`, the core accepting a turn already ended. */
  async #interrupt(turn: string): Promise<void> {
    try {
      await this.send({ type: "turn.interrupt", turnId: turn });
    } catch (e: unknown) {
      console.warn("turn.interrupt did not reach the core", e);
    }
  }

  #answer(id: number, outcome: CallOutcome, text: string): void {
    this.#pending.delete(id);
    if (!this.#closed) this.post({ type: "result", id, outcome, text });
  }

  #changed(): void {
    if (!this.#closed) this.post({ type: "changed" });
  }
}

/** The text parts of `result`, one after the other. */
function textOf(result: ToolResult): string {
  return result.content
    .flatMap((part) => (part.type === "text" ? [part.text] : []))
    .join("\n");
}

/**
 * The HUD's tokens a page receives, so its window looks like Jarvis: the
 * colours, the glow, the spacing, the type scale, the shapes and the
 * motion; every one `kit.css` reads is here.
 */
export const THEME_TOKENS = [
  "--color-bg",
  "--color-surface",
  "--color-surface-raised",
  "--color-text",
  "--color-text-muted",
  "--color-text-soft",
  "--color-accent",
  "--color-accent-fill",
  "--color-on-accent",
  "--color-line",
  "--color-line-faint",
  "--color-line-strong",
  "--color-danger",
  "--color-danger-line",
  "--color-danger-fill",
  "--color-success",
  "--color-warning",
  "--font-sans",
  "--font-condensed",
  "--font-mono",
  "--text-body",
  "--text-small",
  "--weight-regular",
  "--weight-medium",
  "--weight-semibold",
  "--tracking-condensed",
  "--tracking-button",
  "--leading-body",
  "--leading-list",
  "--radius",
  "--stroke-hairline",
  "--layer-under",
  "--clip-chamfer-sm",
  "--clip-chamfer-edge-sm",
  "--target-min",
  "--target-compact",
  "--field-min",
  "--area-min",
  "--focus-ring",
  "--focus-offset",
  "--focus-offset-chamfer",
  "--shadow-glow",
  "--duration-switch",
  "--ease-fade",
  "--space-4",
  "--space-8",
  "--space-12",
  "--space-16",
  "--space-24",
  "--space-32",
] as const;

/** A font the page adds to its own (`FontFace`): its family, weight and file. */
export interface PageFont {
  family: string;
  weight: number;
  data: ArrayBuffer;
}

/**
 * The HUD's look, as a page needs it to look like Jarvis: the tokens' values,
 * the colour scheme its root must take, the sheet of its text, buttons,
 * fields and lists (`kit.css`), and the fonts that sheet names.
 *
 * The page's root takes the scheme of the frame: when the two differ, the
 * browser paints the page's canvas opaque instead of transparent
 * (CSS Color Adjustment 1, `color-scheme`), a dark square on the window.
 */
export interface Look {
  theme: Record<string, string>;
  colorScheme: string;
  style: string;
  fonts: PageFont[];
}

/** The values of the theme tokens on `element`, as the HUD draws them now. */
export function themeOf(element: Element): Record<string, string> {
  const style = getComputedStyle(element);
  const theme: Record<string, string> = {};
  for (const token of THEME_TOKENS) {
    const value = style.getPropertyValue(token).trim();
    if (value !== "") theme[token] = value;
  }
  return theme;
}

/** The HUD's look on `element`, as the page's frame inherits it. */
export function lookOf(element: Element): Look {
  const scheme = getComputedStyle(element).getPropertyValue("color-scheme").trim();
  return { theme: themeOf(element), colorScheme: scheme === "" ? "normal" : scheme, style: KIT, fonts: pageFonts() };
}

/**
 * The fonts the kit names, in the weights it uses. A page's CSP serves fonts
 * from its own folder only; a `FontFace` built from bytes fetches nothing.
 */
const FONTS = [
  { family: "Saira", weight: 400, url: sairaRegular },
  { family: "Saira Condensed", weight: 500, url: condensedMedium },
  { family: "Saira Condensed", weight: 600, url: condensedSemibold },
] as const;

let fonts: PageFont[] | null = null;

function pageFonts(): PageFont[] {
  fonts ??= FONTS.map(({ family, weight, url }) => ({ family, weight, data: bytes(url) }));
  return fonts;
}

/** The bytes of a `data:` URL in base 64, as Vite inlines a file. */
function bytes(url: string): ArrayBuffer {
  const binary = atob(url.slice(url.indexOf(",") + 1));
  const data = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) data[i] = binary.charCodeAt(i);
  return data.buffer;
}
