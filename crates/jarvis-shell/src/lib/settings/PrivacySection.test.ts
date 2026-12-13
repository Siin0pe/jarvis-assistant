// @vitest-environment happy-dom
// « Confidentialité » against a fake core: the web search's switch, the
// screens that erase, and the folders opened by name.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { PluginInfo } from "../protocol/PluginInfo";
import type { Navigator } from "../nav/navigator.svelte";
import { HudStore } from "../stores/hud.svelte";
import { find, render } from "../ui/test/mount";
import PrivacySection from "./PrivacySection.svelte";

function plugin(id: string, name: string): PluginInfo {
  return {
    manifest: {
      plugin: { id, name, description: "", version: "1.0.0", api: "1", defaultEnabled: true, permissions: ["network"], hosts: [] },
      engine: null,
      front: null,
      interface: null,
      settings: [],
    },
    state: { status: "running" },
  };
}

const LISTED: CommandOutcome = {
  status: "plugins",
  plugins: [plugin("jarvis.websearch", "Recherche Web"), plugin("jarvis.files", "Fichiers")],
};

type Answers = Partial<Record<Command["type"], CommandOutcome>>;

/** A core that answers each command type from `answers`, `unavailable` otherwise. */
function core(answers: Answers): { send: Send; sent: Command[] } {
  const sent: Command[] = [];
  const send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    return answers[command.type] ?? { status: "rejected", error: { code: "unavailable", command: command.type } };
  });
  return { send, sent };
}

async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

const nav = () => ({ open: vi.fn() }) as unknown as Navigator;

function mount(answers: Answers, navigator = nav()): { root: HTMLElement; sent: Command[] } {
  const { send, sent } = core(answers);
  const store = new HudStore({ now: () => 0 });
  const root = render(PrivacySection, { hud: store.state, send, nav: navigator });
  return { root, sent };
}

/** The row's button whose name is `name`. */
function button(root: HTMLElement, name: string): HTMLButtonElement {
  const row = [...root.querySelectorAll("li")].find((li) => li.querySelector("span")?.textContent === name);
  const found = row?.querySelector("button");
  if (found === null || found === undefined) throw new Error(`no row ${name}`);
  return found;
}

describe("PrivacySection", () => {
  it("switches the web search off and on", async () => {
    const { root, sent } = mount({ "plugin.list": LISTED, "plugin.disable": { status: "accepted" } });
    await settle();
    const input = find<HTMLInputElement>(root, "input[role=switch]");
    expect(root.querySelector(`label[for="${input.id}"]`)?.textContent).toBe("Recherche web");
    expect(input.checked).toBe(true);
    input.click();
    await settle();
    expect(sent).toContainEqual({ type: "plugin.disable", pluginId: "jarvis.websearch" });
    expect(input.checked).toBe(false);
  });

  it("draws no switch when the core lists no web search", async () => {
    const { root } = mount({});
    await settle();
    expect(root.querySelector("input[role=switch]")).toBeNull();
  });

  it("opens the screens that erase memories and conversations", async () => {
    const navigator = nav();
    const { root } = mount({}, navigator);
    await settle();
    button(root, "Souvenirs").click();
    button(root, "Historique").click();
    expect(navigator.open).toHaveBeenCalledWith({ name: "settings", section: "listening" });
    expect(navigator.open).toHaveBeenCalledWith({ name: "history" });
  });

  it("opens the data folder and the logs by name", async () => {
    const { root, sent } = mount({ "folder.open": { status: "accepted" } });
    await settle();
    button(root, "Données").click();
    button(root, "Journaux").click();
    await settle();
    expect(sent).toContainEqual({ type: "folder.open", folder: "data" });
    expect(sent).toContainEqual({ type: "folder.open", folder: "logs" });
    expect(root.querySelector("[role=alert]")).toBeNull();
  });

  it("says when a folder did not open", async () => {
    const { root } = mount({});
    await settle();
    button(root, "Journaux").click();
    await settle();
    expect(find(root, "[role=alert]").textContent).toBe("Jarvis n'a pas pu ouvrir le dossier.");
  });
});
