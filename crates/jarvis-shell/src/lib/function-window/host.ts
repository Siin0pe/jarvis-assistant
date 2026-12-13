// The rules between a plugin's window and the core: where its page is
// served, what of the core it hears, and what it may ask. The page sits in a
// sandboxed frame of an opaque origin (`PluginFrame.svelte`) and talks only
// through `postMessage`: it runs its own plugin's tools (`tool.run`, which
// the core announces and validates like any call) and hears the events of
// its own calls. Nothing else reaches it, and nothing else leaves it.

import type { KeySystem } from "../platform";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { EventEnvelope } from "../protocol/EventEnvelope";
import type { JsonValue } from "../protocol/serde_json/JsonValue";
import type { PluginInfo } from "../protocol/PluginInfo";
import type { PluginId } from "../protocol/PluginId";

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

/** What the page may ask: run one of its plugin's tools. */
export interface RunRequest {
  /** The page's own number, given back with the outcome. */
  requestId: number;
  tool: string;
  arguments: { [key in string]: JsonValue };
  /** What the user pressed, kept as the turn's request. */
  label: string;
}

/** What the HUD tells the page. */
export type ToPage =
  /** The HUD's language and look, at load and at each change of theme. */
  | { type: "jarvis.hello"; lang: string; theme: Record<string, string> }
  /** An event of the page's own calls. */
  | { type: "jarvis.event"; event: EventEnvelope }
  /** The core's answer to a `tool.run`, or the HUD's refusal (`null`). */
  | { type: "jarvis.outcome"; requestId: number; outcome: CommandOutcome | null };

/** Bounds of what a page may send: a label and a request are short. */
const MAX_LABEL = 120;
const MAX_ARGUMENTS = 16_384;

/**
 * The run a page's message asks for, or `null` for anything else: a message
 * of another shape, a tool that is not one of `plugin`'s, arguments that
 * are not an object or too long. The tools are the manifest's
 * (`[engine] tools`), the core checking again that the plugin runs them.
 */
export function readRequest(plugin: PluginInfo, data: unknown): RunRequest | null {
  if (typeof data !== "object" || data === null) return null;
  const message = data as Record<string, unknown>;
  if (message.type !== "tool.run") return null;
  const { requestId, tool, label } = message;
  const args = message.arguments ?? {};
  if (typeof requestId !== "number" || !Number.isSafeInteger(requestId)) return null;
  if (typeof tool !== "string" || !ownTools(plugin).includes(tool)) return null;
  if (typeof label !== "string" || label.trim() === "" || label.length > MAX_LABEL) return null;
  if (typeof args !== "object" || args === null || Array.isArray(args)) return null;
  if (JSON.stringify(args).length > MAX_ARGUMENTS) return null;
  return { requestId, tool, arguments: args as { [key in string]: JsonValue }, label };
}

/** The tools `plugin` declares. */
function ownTools(plugin: PluginInfo): string[] {
  return plugin.manifest.engine?.tools.map((tool) => tool.name) ?? [];
}

/** The command a request becomes: the plugin's id set here, never by the page. */
export function runCommand(plugin: PluginId, request: RunRequest): Command {
  return {
    type: "tool.run",
    pluginId: plugin,
    tool: request.tool,
    arguments: request.arguments,
    label: request.label,
  };
}

/** The events held while the core has not yet answered a `tool.run`: a
 * window's turn is one call, a handful of events. Past it the oldest goes. */
const MAX_HELD = 64;

/**
 * What a window hears of the core's events: the plan, the calls, their
 * progress and results when they are its plugin's, and the end of a turn
 * it started. A result names only its call, so the calls seen are kept.
 *
 * The core starts a turn, then answers the `tool.run` that asked it, so
 * the turn's first events can reach the HUD ahead of the answer that
 * names it. While a `tool.run` waits for its answer, the events of a turn
 * not yet known are held, and given back in order once the answer came:
 * the page hears a turn's events after the answer that tells it the turn
 * is its own.
 */
export class EventFilter {
  readonly #calls = new Set<string>();
  readonly #turns = new Set<string>();
  #waiting = 0;
  #held: EventEnvelope[] = [];

  constructor(readonly plugin: PluginId) {}

  /** A `tool.run` sent to the core, its answer not come yet. */
  asked(): void {
    this.#waiting += 1;
  }

  /**
   * The core's answer to a `tool.run`, `null` when it never came: returns
   * the held events the page hears at once, in the order they came.
   */
  answered(outcome: CommandOutcome | null): EventEnvelope[] {
    this.#waiting = Math.max(0, this.#waiting - 1);
    if (outcome?.status === "turn_started") this.#turns.add(outcome.turnId);
    const held = this.#held;
    this.#held = [];
    return held.filter((envelope) => this.admits(envelope));
  }

  /**
   * Whether the window hears `envelope` at once; an event of a turn that may
   * be the answer still awaited is held and `false` returned.
   */
  admits(envelope: EventEnvelope): boolean {
    if (!this.#ofPlugin(envelope)) return false;
    const turn = envelope.turnId;
    if (this.#waiting > 0 && turn !== null && !this.#turns.has(turn)) {
      this.#hold(envelope);
      return false;
    }
    if (envelope.event.type !== "turn.ended") return true;
    if (turn === null || !this.#turns.has(turn)) return false;
    this.#turns.delete(turn);
    return true;
  }

  /** Whether `envelope` is one of the events a window may hear at all. */
  #ofPlugin(envelope: EventEnvelope): boolean {
    const event = envelope.event;
    switch (event.type) {
      case "tool.plan":
        return event.plan.calls.some((planned) => planned.call.pluginId === this.plugin);
      case "tool.call":
        if (event.call.pluginId !== this.plugin) return false;
        this.#calls.add(event.call.id);
        return true;
      case "tool.progress":
        return this.#calls.has(event.callId);
      case "tool.result":
        return this.#calls.has(event.result.callId);
      case "turn.ended":
        return true;
      default:
        return false;
    }
  }

  #hold(envelope: EventEnvelope): void {
    this.#held.push(envelope);
    if (this.#held.length > MAX_HELD) this.#held.shift();
  }
}

/**
 * The HUD's tokens a page receives, so its window looks like Jarvis: the
 * colours, the spacing, the type scale and the shapes. The fonts' names
 * come with them; the files stay the HUD's.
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
  "--color-success",
  "--color-warning",
  "--font-sans",
  "--font-condensed",
  "--font-mono",
  "--text-body",
  "--text-small",
  "--text-caption",
  "--text-section",
  "--weight-regular",
  "--weight-medium",
  "--weight-semibold",
  "--tracking-condensed",
  "--leading-body",
  "--radius",
  "--stroke-hairline",
  "--clip-chamfer-sm",
  "--target-compact",
  "--field-min",
  "--focus-ring",
  "--space-4",
  "--space-8",
  "--space-12",
  "--space-16",
  "--space-24",
  "--space-32",
] as const;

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
