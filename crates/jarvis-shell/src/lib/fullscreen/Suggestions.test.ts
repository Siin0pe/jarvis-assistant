// @vitest-environment happy-dom
// The suggestions at rest: only what works now, accounts first and three at
// most, in the settings' language; the row sends its visible phrase with a
// click or Enter, marks its buttons while the core answers, and shows a
// refusal.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { ConnectionId } from "../protocol/ConnectionId";
import type { ConnectionInfo } from "../protocol/ConnectionInfo";
import type { Localized } from "../protocol/Localized";
import type { PermissionSettings } from "../protocol/PermissionSettings";
import type { PluginId } from "../protocol/PluginId";
import type { PluginInfo } from "../protocol/PluginInfo";
import type { PluginState } from "../protocol/PluginState";
import type { ToolPolicy } from "../protocol/ToolPolicy";
import { texts } from "../texts";
import { find, render } from "../ui/test/mount";
import Suggestions from "./Suggestions.svelte";
import { suggestionsFor } from "./suggestions";

const NO_RULES: PermissionSettings = { revision: 0, rules: [], protectedFolders: [], forbiddenFolders: [], folderDeletion: false };

function denied(...tools: string[]): PermissionSettings {
  return { ...NO_RULES, rules: tools.map((tool) => ({ tool, effect: "deny" as const })) };
}

function tool(name: string, suggestion?: Localized): ToolPolicy {
  return {
    name,
    effect: { changes: false, reversible: true, leaves: false, ask: "never" as const },
    confirmWhen: null,
    shallow: false,
    summary: null,
    paths: [],
    ids: [],
    alwaysAllowBy: null,
    untrustedOutput: false,
    hearsRequest: false,
    opens: [],
    ...(suggestion === undefined ? {} : { suggestion }),
  };
}

function plugin(id: string, tools: ToolPolicy[], state: PluginState = { status: "running" }): PluginInfo {
  return {
    manifest: {
      plugin: {
        id: id as PluginId,
        name: { en: id },
        description: { en: "" },
        version: "0.1.0",
        api: "1",
        defaultEnabled: true,
        permissions: [],
        hosts: [],
        requires: [],
      },
      engine: { mcp: [], skills: null, tools },
      front: null,
      settings: [],
    },
    state,
  };
}

const PHRASES: Record<string, Localized> = {
  list_events: { en: "What's on my calendar?", fr: "Qu'est-ce que j'ai de prévu ?" },
  search_threads: { en: "Search my e-mails", fr: "Cherche dans mes e-mails" },
};

/** An account whose tools carry the phrase the core published, if any. */
function connection(id: string, tools: string[], connected: boolean, phrases = PHRASES): ConnectionInfo {
  return {
    connection: {
      kind: "online",
      id: id as ConnectionId,
      name: "Compte",
      url: "https://example.test/mcp/v1",
      publisher: "Google",
    },
    state: connected
      ? {
          status: "connected",
          tools: tools.map((name) => ({
            name,
            description: "",
            effect: { changes: true, reversible: true, leaves: true, ask: "default" as const },
            ...(phrases[name] === undefined ? {} : { suggestion: phrases[name] }),
          })),
        }
      : { status: "disconnected" },
  };
}

describe("the suggestions' choice", () => {
  const TIME = { en: "What time is it?", fr: "Quelle heure est-il ?" };
  const clock = plugin("jarvis.x", [tool("x.time", TIME)]);

  it("no_suggestion_of_a_function_off", () => {
    expect(suggestionsFor([clock], {}, [], NO_RULES, "fr")).toEqual([
      { id: "plugin:jarvis.x", text: "Quelle heure est-il ?", lang: "fr" },
    ]);

    // A function disabled or failed offers nothing.
    expect(suggestionsFor([clock], { ["jarvis.x" as PluginId]: { status: "disabled" } }, [], NO_RULES, "fr")).toEqual([]);
    expect(
      suggestionsFor([clock], { ["jarvis.x" as PluginId]: { status: "failed", reason: "boom" } }, [], NO_RULES, "fr"),
    ).toEqual([]);

    // « Jamais » hides the tool's suggestion, for a plugin and an account.
    expect(suggestionsFor([clock], {}, [], denied("x.time"), "fr")).toEqual([]);
    expect(suggestionsFor([], {}, [connection("c1", ["list_events"], true)], denied("list_events"), "fr")).toEqual([]);

    // A disconnected account offers nothing; connected with the tool, it does.
    expect(suggestionsFor([], {}, [connection("c1", ["list_events"], false)], NO_RULES, "fr")).toEqual([]);
    expect(suggestionsFor([], {}, [connection("c1", ["list_events"], true)], NO_RULES, "fr")).toEqual([
      { id: "account:list_events", text: "Qu'est-ce que j'ai de prévu ?", lang: "fr" },
    ]);

    // The phrase is the one the core published: a tool without one offers none,
    // whatever its name.
    expect(suggestionsFor([], {}, [connection("c1", ["list_events"], true, {})], NO_RULES, "fr")).toEqual([]);
    // Two accounts of one server offer it once.
    const twice = [connection("c1", ["list_events"], true), connection("c2", ["list_events"], true)];
    expect(suggestionsFor([], {}, twice, NO_RULES, "fr")).toHaveLength(1);

    // Unreadable permissions show nothing at all.
    expect(suggestionsFor([clock], {}, [connection("c1", ["list_events"], true)], null, "fr")).toEqual([]);
  });

  it("offers accounts first, one per plugin, three at most, in the settings' language", () => {
    const calendar = connection("c1", ["list_events"], true);
    const gmail = connection("c2", ["search_threads"], true);
    const plugins = [
      plugin("jarvis.a", [
        tool("a.one", { en: "One", fr: "Un" }),
        tool("a.two", { en: "Two", fr: "Deux" }),
      ]),
      plugin("jarvis.b", [tool("b.one", { en: "Three", fr: "Trois" })]),
      plugin("jarvis.c", [tool("c.one", { en: "Four", fr: "Quatre" })]),
    ];

    expect(suggestionsFor(plugins, {}, [calendar, gmail], NO_RULES, "fr")).toEqual([
      { id: "account:list_events", text: "Qu'est-ce que j'ai de prévu ?", lang: "fr" },
      { id: "account:search_threads", text: "Cherche dans mes e-mails", lang: "fr" },
      { id: "plugin:jarvis.a", text: "Un", lang: "fr" },
    ]);
    expect(suggestionsFor(plugins, {}, [calendar], NO_RULES, "en")).toEqual([
      { id: "account:list_events", text: "What's on my calendar?", lang: "en" },
      { id: "plugin:jarvis.a", text: "One", lang: "en" },
      { id: "plugin:jarvis.b", text: "Three", lang: "en" },
    ]);
  });

  it("reads the plugin state last published by the core", () => {
    const stopped = plugin("jarvis.x", [tool("x.time", TIME)]);
    expect(
      suggestionsFor([stopped], { ["jarvis.x" as PluginId]: { status: "running" } }, [], NO_RULES, "fr"),
    ).toEqual([{ id: "plugin:jarvis.x", text: "Quelle heure est-il ?", lang: "fr" }]);
  });
});

/** Lets the command's answer land and the page follow it. */
async function answered(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

const SUGGESTIONS = [{ id: "plugin:jarvis.x", text: "Quelle heure est-il ?", lang: "fr" as const }];

function mounted(answer: CommandOutcome = { status: "accepted" }) {
  const sent: Command[] = [];
  const send = vi.fn<Send>(async (command) => {
    sent.push(command);
    return answer;
  });
  const root = render(Suggestions, { suggestions: SUGGESTIONS, send });
  return { root, sent, send };
}

describe("the suggestions' row", () => {
  it("sends the visible phrase with turn.submit on a click or Enter", async () => {
    const { root, sent } = mounted();
    const button = find<HTMLButtonElement>(root, "button");
    expect(button.textContent?.trim()).toBe("Quelle heure est-il ?");

    button.click();
    await answered();
    expect(sent).toEqual([{ type: "turn.submit", text: "Quelle heure est-il ?", attachments: null }]);

    const enter = new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true });
    button.dispatchEvent(enter);
    expect(enter.defaultPrevented).toBe(true);
    await answered();
    expect(sent).toEqual([
      { type: "turn.submit", text: "Quelle heure est-il ?", attachments: null },
      { type: "turn.submit", text: "Quelle heure est-il ?", attachments: null },
    ]);
  });

  it("marks the buttons aria-disabled while sending and shows the core's refusal", async () => {
    let answer: (outcome: CommandOutcome) => void = () => {};
    const send = vi.fn<Send>(() => new Promise<CommandOutcome>((resolve) => (answer = resolve)));
    const root = render(Suggestions, { suggestions: SUGGESTIONS, send });
    const button = find<HTMLButtonElement>(root, "button");

    button.click();
    flushSync();
    expect(button.getAttribute("aria-disabled")).toBe("true");
    button.click();
    expect(send).toHaveBeenCalledOnce();

    answer({ status: "rejected", error: { code: "model_unavailable" } });
    await vi.waitFor(() => expect(find(root, "[role=alert]").textContent).toBe(texts.entry.modelUnavailable));
    expect(button.getAttribute("aria-disabled")).toBeNull();
  });

  it("says when the core could not be reached", async () => {
    const send = vi.fn<Send>(async () => {
      throw new Error("out of reach");
    });
    const root = render(Suggestions, { suggestions: SUGGESTIONS, send });
    find<HTMLButtonElement>(root, "button").click();
    await vi.waitFor(() => expect(find(root, "[role=alert]").textContent).toBe(texts.entry.unreachable));
  });
});
