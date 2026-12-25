// @vitest-environment happy-dom
// « Fonctions » against a fake core: the plugins listed, one switched off
// from its page or from the list, a refusal, a tool's permission sent as a rule,
// the rules on one value taken off, and the section when the core lists
// none.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { Event } from "../protocol/Event";
import type { PermissionSettings } from "../protocol/PermissionSettings";
import type { PluginInfo } from "../protocol/PluginInfo";
import type { ToolPolicy } from "../protocol/ToolPolicy";
import { HudStore } from "../stores/hud.svelte";
import { texts } from "../texts";
import { find, render } from "../ui/test/mount";
import FunctionsSection from "./FunctionsSection.svelte";

const tool = (name: string, fr: string, readOnly: boolean, confirm: ToolPolicy["confirm"] = null): ToolPolicy => ({
  name,
  confirm,
  confirmWhen: null,
  access: readOnly ? "reads" : "changes",
  summary: null,
  label: { en: name, fr },
  paths: [],
  ids: [],
  alwaysAllowBy: null,
  untrustedOutput: false,
  liveData: false,
  opens: [],
  showsScreen: false,
});

const plugin = (
  id: string,
  name: string,
  tools: ToolPolicy[],
  permissions: PluginInfo["manifest"]["plugin"]["permissions"] = ["network"],
  hosts: string[] = ["api.search.brave.com"],
  status: PluginInfo["state"] = { status: "running" },
): PluginInfo => ({
  manifest: {
    plugin: {
      id,
      name,
      description: `${name} fait une chose.`,
      version: "0.1.0",
      api: "1",
      defaultEnabled: true,
      permissions,
      hosts,
      requires: [],
    },
    engine: { mcp: [], skills: null, hooks: [], tools },
    front: null,
    interface: null,
    settings: [],
  },
  state: status,
});

const WEB = plugin("jarvis.websearch", "Recherche web", [
  tool("websearch.search", "Chercher sur le web", true),
  tool("websearch.read", "Lire une page web", true),
]);
const FILES = plugin(
  "jarvis.files",
  "Fichiers",
  [tool("files.write", "Écrire un fichier", false), tool("files.delete", "Supprimer un fichier", false, "delete_file")],
  ["files"],
  [],
  { status: "disabled" },
);

const LIST: CommandOutcome = { status: "plugins", plugins: [WEB, FILES] };

const SETTINGS: PermissionSettings = {
  revision: 4,
  rules: [
    { tool: "files.delete", argument: "/path", pattern: "C:\\a.txt", effect: "allow" },
    { tool: "files.write", argument: "/path", pattern: "D:\\Projets\\brouillon[*].txt", effect: "allow" },
    { tool: "files.delete", argument: "/path", pattern: "C:\\b.txt", effect: "deny" },
  ],
  protectedFolders: [],
  forbiddenFolders: [],
};

const PERMISSIONS: CommandOutcome = { status: "permission_settings", settings: SETTINGS, dataFolder: "C:\\data" };

type Answers = Partial<Record<Command["type"], CommandOutcome | Error>>;

/** A core that answers each command type from `answers`, `unavailable` otherwise. */
function core(answers: Answers): { send: Send; sent: Command[] } {
  const sent: Command[] = [];
  const send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    const answer = answers[command.type];
    if (answer instanceof Error) throw answer;
    return answer ?? { status: "rejected", error: { code: "unavailable", command: command.type } };
  });
  return { send, sent };
}

/** Lets the fake core answer, then draws. */
async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

function mount(answers: Answers): { root: HTMLElement; sent: Command[]; store: HudStore } {
  const store = new HudStore({ now: () => 0 });
  const { send, sent } = core(answers);
  const root = render(FunctionsSection, { hud: store.state, send, nav: { open: () => {} } });
  return { root, sent, store };
}

function publish(store: HudStore, event: Event): void {
  const seq = (store.state.seq ?? 0) + 1;
  store.receive({ seq, tsMs: seq, turnId: null, event });
  flushSync();
}

function button(root: ParentNode, label: string): HTMLButtonElement {
  const found = [...root.querySelectorAll("button")].find((one) => one.textContent?.trim().startsWith(label));
  if (found === undefined) throw new Error(`no button ${label}`);
  return found;
}

/** The pressed level of the tool named `title`. */
function levelOf(root: HTMLElement, title: string): string | undefined {
  const group = find(root, `[role=group][aria-label="${title}"]`);
  return group.querySelector('button[aria-pressed="true"]')?.textContent?.trim();
}

function levels(root: HTMLElement, title: string): string[] {
  const group = find(root, `[role=group][aria-label="${title}"]`);
  return [...group.querySelectorAll("button")].map((one) => one.textContent?.trim() ?? "");
}

/** The « Retirer » of the rule on `value`. */
function removeRule(root: HTMLElement, value: string): HTMLButtonElement {
  const found = [...root.querySelectorAll<HTMLButtonElement>(".rules button")].find(
    (one) => one.getAttribute("aria-label") === `Retirer la règle ${value}`,
  );
  if (found === undefined) throw new Error(`no rule ${value}`);
  return found;
}

/** The rules shown under the tool named `tool`. */
function ruleTexts(root: HTMLElement, tool: string): string[] {
  const line = [...root.querySelectorAll<HTMLElement>("li.tool")].find((one) => one.dataset.tool === tool);
  if (line === undefined) throw new Error(`no tool ${tool}`);
  return [...line.querySelectorAll(".rule")].map((one) => one.textContent?.trim() ?? "");
}

function row(root: HTMLElement, name: string): HTMLButtonElement {
  const found = [...root.querySelectorAll<HTMLButtonElement>("button.row")].find(
    (one) => one.querySelector(".name")?.textContent === name,
  );
  if (found === undefined) throw new Error(`no row ${name}`);
  return found;
}

function rowNames(root: HTMLElement): string[] {
  return [...root.querySelectorAll(".row .name")].map((name) => name.textContent ?? "");
}

describe("FunctionsSection", () => {
  it("lists the plugins with their state, and opens the first one's page", async () => {
    const { root } = mount({ "plugin.list": LIST, "permission.settings": PERMISSIONS });
    await settle();
    expect(rowNames(root)).toEqual(["Recherche web", "Fichiers"]);
    expect(root.textContent).toContain("1 activée sur 2");
    expect(root.textContent).toContain("2 outils · activée");
    expect(find(root, "h3").textContent).toBe("Recherche web");
    expect(find<HTMLInputElement>(root, ".card input[role=switch]").checked).toBe(true);
    // Its network reaches the hosts its manifest names, in amber.
    expect(find(root, ".access .outside").textContent).toContain("api.search.brave.com");
  });

  it("marks the functions that are off in the list, and dims an off function's tools", async () => {
    const { root, store } = mount({ "plugin.list": LIST, "permission.settings": PERMISSIONS });
    await settle();
    const [web, files] = root.querySelectorAll(".item");
    expect(web.classList.contains("off")).toBe(false);
    expect(files.classList.contains("off")).toBe(true);
    expect([web, files].map((item) => find<HTMLInputElement>(item, "input[role=switch]").checked)).toEqual([
      true,
      false,
    ]);
    expect(find(root, ".card").classList.contains("off")).toBe(false);

    row(root, "Fichiers").click();
    flushSync();
    expect(find(root, ".card").classList.contains("off")).toBe(true);

    publish(store, { type: "plugin.state", pluginId: "jarvis.websearch", state: { status: "failed", reason: "crashed" } });
    expect(find(root, ".item .detail").classList.contains("problem")).toBe(true);
  });

  it("switches a function from its line in the list, and shows its page", async () => {
    const { root, sent } = mount({ "plugin.list": LIST, "plugin.enable": { status: "accepted" } });
    await settle();
    const files = root.querySelectorAll(".item")[1];
    find<HTMLInputElement>(files, "input[role=switch]").click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "plugin.enable", pluginId: "jarvis.files" });
    expect(find(root, "h3").textContent).toBe("Fichiers");
    expect(find<HTMLInputElement>(files, "input[role=switch]").checked).toBe(true);
    expect(find<HTMLInputElement>(root, ".card input[role=switch]").checked).toBe(true);
  });

  it("disables a plugin, keeps the core's answer, then follows plugin.state", async () => {
    const { root, sent, store } = mount({ "plugin.list": LIST, "plugin.disable": { status: "accepted" } });
    await settle();
    find<HTMLInputElement>(root, ".card input[role=switch]").click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "plugin.disable", pluginId: "jarvis.websearch" });
    expect(find<HTMLInputElement>(root, ".card input[role=switch]").checked).toBe(false);

    publish(store, { type: "plugin.state", pluginId: "jarvis.websearch", state: { status: "starting" } });
    expect(find<HTMLInputElement>(root, ".card input[role=switch]").checked).toBe(true);
    expect(root.textContent).toContain("démarrage…");
  });

  it("reads « démarrage… » as soon as the core accepts a switch turned on, then follows plugin.state", async () => {
    const { root, store } = mount({ "plugin.list": LIST, "plugin.enable": { status: "accepted" } });
    await settle();
    row(root, "Fichiers").click();
    flushSync();
    find<HTMLInputElement>(root, ".card input[role=switch]").click();
    await settle();
    expect(find(root, ".card .meta").textContent).toContain(texts.functions.starting);
    expect(row(root, "Fichiers").textContent).toContain(texts.functions.starting);

    publish(store, { type: "plugin.state", pluginId: "jarvis.files", state: { status: "starting" } });
    publish(store, { type: "plugin.state", pluginId: "jarvis.files", state: { status: "running" } });
    expect(find(root, ".card .meta").textContent).toContain(texts.functions.on);
    expect(row(root, "Fichiers").textContent).toContain(texts.functions.on);

    publish(store, { type: "plugin.state", pluginId: "jarvis.files", state: { status: "failed", reason: "exit 1" } });
    expect(find(root, ".card .meta").textContent).toContain(texts.functions.failed);
    expect(row(root, "Fichiers").textContent).toContain(texts.functions.failed);
  });

  it("opens on the page of the function the screen names", async () => {
    const store = new HudStore({ now: () => 0 });
    const { send } = core({ "plugin.list": LIST });
    const root = render(FunctionsSection, { hud: store.state, send, nav: { open: () => {} }, opened: "jarvis.files" });
    await settle();
    expect(find(root, "h3").textContent).toBe("Fichiers");
  });

  it("puts the switch back and says why when the core refuses", async () => {
    const { root } = mount({
      "plugin.list": LIST,
      "plugin.disable": { status: "rejected", error: { code: "unknown_plugin", pluginId: "jarvis.websearch" } },
    });
    await settle();
    find<HTMLInputElement>(root, ".card input[role=switch]").click();
    await settle();
    expect(find<HTMLInputElement>(root, ".card input[role=switch]").checked).toBe(true);
    expect(root.textContent).toContain("Cette fonction n'existe plus.");
  });

  it("names what a plugin's switch turns on too, and turns them on with one command", async () => {
    const office = plugin("jarvis.office", "Bureautique", [], ["office"], [], { status: "disabled" });
    const study = plugin("jarvis.study", "Révisions", [], ["files"], [], { status: "disabled" });
    study.manifest.plugin.requires = ["jarvis.office"];
    const { root, sent } = mount({
      "plugin.list": { status: "plugins", plugins: [study, office] },
      "plugin.enable": { status: "accepted" },
    });
    await settle();
    expect(find(root, ".card").textContent).toContain("Active aussi : Bureautique");
    find<HTMLInputElement>(root, ".card input[role=switch]").click();
    await settle();
    expect(sent.filter((one) => one.type === "plugin.enable")).toEqual([
      { type: "plugin.enable", pluginId: "jarvis.study" },
    ]);
  });

  it("asks first when turning off a plugin others on need, and turns off both on the answer", async () => {
    const office = plugin("jarvis.office", "Bureautique", [], ["office"], []);
    const study = plugin("jarvis.study", "Révisions", [], ["files"], []);
    study.manifest.plugin.requires = ["jarvis.office"];
    const { root, sent } = mount({
      "plugin.list": { status: "plugins", plugins: [office, study] },
      "plugin.disable": { status: "accepted" },
    });
    await settle();
    find<HTMLInputElement>(root, ".card input[role=switch]").click();
    await settle();
    expect(sent.some((one) => one.type === "plugin.disable")).toBe(false);
    expect(find(root, ".confirm").textContent).toContain("Révisions a besoin de Bureautique.");
    expect(find<HTMLInputElement>(root, ".card input[role=switch]").checked).toBe(true);

    button(root, "Annuler").click();
    flushSync();
    expect(root.querySelector(".confirm")).toBeNull();

    find<HTMLInputElement>(root, ".card input[role=switch]").click();
    await settle();
    button(root, "Désactiver les deux").click();
    await settle();
    expect(sent.filter((one) => one.type === "plugin.disable")).toEqual([
      { type: "plugin.disable", pluginId: "jarvis.office" },
    ]);
    expect(root.querySelector(".confirm")).toBeNull();
  });

  it("shows each tool's permission as its default and the rules give it", async () => {
    const { root } = mount({ "plugin.list": LIST, "permission.settings": PERMISSIONS });
    await settle();
    expect(levelOf(root, "Chercher sur le web")).toBe("Toujours");
    expect(root.textContent).toContain("Lit seulement");
    row(root, "Fichiers").click();
    flushSync();
    expect(levelOf(root, "Écrire un fichier")).toBe("Toujours");
    // A tool that asks for confirmation is asked by default, and offers the
    // three choices.
    expect(levelOf(root, "Supprimer un fichier")).toBe("Demander");
    expect(levels(root, "Supprimer un fichier")).toEqual(["Toujours", "Demander", "Jamais"]);
    expect(root.textContent).toContain("Supprime tes données");
  });

  it("sends a tool's permission as a rule on the whole tool, at the core's revision", async () => {
    const { root, sent } = mount({
      "plugin.list": LIST,
      "permission.settings": PERMISSIONS,
      "permission.update": { status: "accepted" },
    });
    await settle();
    const group = find(root, '[role=group][aria-label="Lire une page web"]');
    button(group, "Demander").click();
    await settle();
    expect(sent.at(-1)).toEqual({
      type: "permission.update",
      settings: {
        ...SETTINGS,
        rules: [...SETTINGS.rules, { tool: "websearch.read", argument: null, pattern: null, effect: "ask" }],
      },
    });
    expect(levelOf(root, "Lire une page web")).toBe("Demander");
    expect(root.textContent).toContain("Enregistré.");

    // Back to the tool's default: the rule goes, at the next revision.
    button(find(root, '[role=group][aria-label="Lire une page web"]'), "Toujours").click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "permission.update", settings: { ...SETTINGS, revision: 5 } });
  });

  it("keeps the permission and says why when the core refuses it", async () => {
    const { root } = mount({
      "plugin.list": LIST,
      "permission.settings": PERMISSIONS,
      "permission.update": { status: "rejected", error: { code: "invalid_argument", reason: "x" } },
    });
    await settle();
    button(find(root, '[role=group][aria-label="Lire une page web"]'), "Jamais").click();
    await settle();
    expect(levelOf(root, "Lire une page web")).toBe("Toujours");
    expect(root.textContent).toContain("Jarvis refuse ce changement.");
  });

  it("asks before every tool of the plugin with one change", async () => {
    const { root, sent } = mount({
      "plugin.list": LIST,
      "permission.settings": PERMISSIONS,
      "permission.update": { status: "accepted" },
    });
    await settle();
    button(root, "Tout demander").click();
    await settle();
    expect(sent.filter((command) => command.type === "permission.update")).toHaveLength(1);
    expect(levelOf(root, "Chercher sur le web")).toBe("Demander");
    expect(levelOf(root, "Lire une page web")).toBe("Demander");
  });

  it("shows under a tool its rules on one of its values, and nothing more under a tool without one", async () => {
    const { root } = mount({ "plugin.list": LIST, "permission.settings": PERMISSIONS });
    await settle();
    expect(root.querySelector(".rules")).toBeNull();
    row(root, "Fichiers").click();
    flushSync();
    expect(ruleTexts(root, "files.write")).toEqual(["Toujours autorisé pour D:\\Projets\\brouillon*.txt"]);
    expect(ruleTexts(root, "files.delete")).toEqual(["Toujours autorisé pour C:\\a.txt", "Toujours refusé pour C:\\b.txt"]);
    // A rule on one value leaves the tool's level as its default.
    expect(levelOf(root, "Supprimer un fichier")).toBe("Demander");
  });

  it("takes a rule off: the settings sent whole on the core's revision, the row gone, the focus kept", async () => {
    const { root, sent } = mount({
      "plugin.list": LIST,
      "permission.settings": PERMISSIONS,
      "permission.update": { status: "accepted" },
    });
    await settle();
    row(root, "Fichiers").click();
    flushSync();
    removeRule(root, "C:\\a.txt").click();
    await settle();
    expect(sent.at(-1)).toEqual({
      type: "permission.update",
      settings: { ...SETTINGS, rules: SETTINGS.rules.slice(1) },
    });
    expect(ruleTexts(root, "files.delete")).toEqual(["Toujours refusé pour C:\\b.txt"]);
    expect(root.textContent).toContain("Règle retirée : C:\\a.txt.");
    expect(document.activeElement?.getAttribute("aria-label")).toBe("Retirer la règle C:\\b.txt");

    // The last rule of the tool: the focus goes to its level.
    removeRule(root, "C:\\b.txt").click();
    await settle();
    expect(sent.at(-1)).toEqual({
      type: "permission.update",
      settings: { ...SETTINGS, revision: 5, rules: [SETTINGS.rules[1]] },
    });
    expect(ruleTexts(root, "files.delete")).toEqual([]);
    expect(document.activeElement?.textContent?.trim()).toBe("Demander");
  });

  it("marks a rule being taken off as waiting without disabling its button", async () => {
    let answer: (outcome: CommandOutcome) => void = () => {};
    const sent: Command[] = [];
    const send = vi.fn((command: Command): Promise<CommandOutcome> => {
      sent.push(command);
      if (command.type === "plugin.list") return Promise.resolve(LIST);
      if (command.type === "permission.settings") return Promise.resolve(PERMISSIONS);
      if (command.type === "permission.update") return new Promise((resolve) => (answer = resolve));
      return Promise.resolve({ status: "rejected", error: { code: "unavailable", command: command.type } });
    });
    const root = render(FunctionsSection, { hud: new HudStore({ now: () => 0 }).state, send, nav: { open: () => {} } });
    await settle();
    row(root, "Fichiers").click();
    flushSync();
    const remove = removeRule(root, "C:\\a.txt");
    remove.click();
    flushSync();
    // `disabled` would throw the focus to `<body>` as the button is pressed.
    expect(remove.getAttribute("aria-disabled")).toBe("true");
    expect(remove.hasAttribute("disabled")).toBe(false);
    remove.click();
    flushSync();
    expect(sent.filter((command) => command.type === "permission.update")).toHaveLength(1);
    answer({ status: "accepted" });
    await settle();
  });

  it("reads the rules again after a conflict, and says so", async () => {
    const newer: PermissionSettings = {
      ...SETTINGS,
      revision: 9,
      rules: [...SETTINGS.rules, { tool: "files.delete", argument: "/path", pattern: "C:\\c.txt", effect: "allow" }],
    };
    const reads = [SETTINGS, newer];
    const send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
      if (command.type === "plugin.list") return LIST;
      if (command.type === "permission.settings") {
        return { status: "permission_settings", settings: reads.shift() ?? newer, dataFolder: "C:\\data" };
      }
      if (command.type === "permission.update") return { status: "rejected", error: { code: "conflict", current: 9 } };
      return { status: "rejected", error: { code: "unavailable", command: command.type } };
    });
    const root = render(FunctionsSection, { hud: new HudStore({ now: () => 0 }).state, send, nav: { open: () => {} } });
    await settle();
    row(root, "Fichiers").click();
    flushSync();
    removeRule(root, "C:\\a.txt").click();
    await settle();
    await settle();
    expect(ruleTexts(root, "files.delete")).toEqual([
      "Toujours autorisé pour C:\\a.txt",
      "Toujours refusé pour C:\\b.txt",
      "Toujours autorisé pour C:\\c.txt",
    ]);
    expect(root.textContent).toContain("ont changé entre-temps");
  });

  it("keeps the rule the core refused to take off, and says it was refused", async () => {
    const { root } = mount({
      "plugin.list": LIST,
      "permission.settings": PERMISSIONS,
      "permission.update": { status: "rejected", error: { code: "invalid_argument", reason: "x" } },
    });
    await settle();
    row(root, "Fichiers").click();
    flushSync();
    removeRule(root, "C:\\a.txt").click();
    await settle();
    expect(ruleTexts(root, "files.delete")).toHaveLength(2);
    expect(root.textContent).toContain("Jarvis refuse ce changement.");
  });

  it("says in one line that the functions are not there while the core lists none", async () => {
    const { root } = mount({});
    await settle();
    expect(find(root, "p.note").textContent).toBe("Les fonctions ne sont pas disponibles.");
    expect(root.querySelector("input[role=switch]")).toBeNull();
  });
});
