// @vitest-environment happy-dom
// « Fonctions » against a fake core: the plugins listed, a line opened and
// closed, one switched off from its line, a refusal, a tool's permission sent as a rule,
// a change refused or behind the core's, and the section when the core lists
// none.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import { setLanguage } from "../language.svelte";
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
import ScreenAgainFixture from "./test/ScreenAgainFixture.svelte";

const tool = (
  name: string,
  fr: string,
  readOnly: boolean,
  ask: "never" | "default" | "each-time" = "never",
  reversible = true,
  leaves = false,
): ToolPolicy => ({
  name,
  effect: { changes: !readOnly, reversible, leaves, ask },
  confirmWhen: null,
  shallow: false,
  summary: null,
  label: { en: name, fr },
  paths: [],
  ids: [],
  alwaysAllowBy: null,
  untrustedOutput: false,
  opens: [],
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
      name: { en: name },
      description: { en: `${name} fait une chose.` },
      version: "0.1.0",
      api: "1",
      defaultEnabled: true,
      permissions,
      hosts,
      requires: [],
    },
    engine: { mcp: [], skills: null, tools },
    front: null,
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
  [tool("files.write", "Écrire un fichier", false), tool("files.delete", "Supprimer un fichier", false, "default", false, false)],
  ["files"],
  [],
  { status: "disabled" },
);

const LIST: CommandOutcome = { status: "plugins", plugins: [WEB, FILES] };

const SETTINGS: PermissionSettings = {
  revision: 4,
  rules: [{ tool: "mail.send", effect: "allow" }],
  protectedFolders: [],
  forbiddenFolders: [],
  folderDeletion: false,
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

/** Opens the line of the function or connection named `name`. */
function openLine(root: HTMLElement, name: string): void {
  row(root, name).click();
  flushSync();
}

/** The function whose page is open. */
function opened(root: HTMLElement): string | null {
  return root.querySelector(".card")?.getAttribute("aria-label") ?? null;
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

function row(root: HTMLElement, name: string): HTMLButtonElement {
  const found = [...root.querySelectorAll<HTMLButtonElement>("button.choose")].find(
    (one) => one.querySelector(".title")?.textContent === name,
  );
  if (found === undefined) throw new Error(`no row ${name}`);
  return found;
}

function rowNames(root: HTMLElement): string[] {
  return [...root.querySelectorAll(".item .title")].map((name) => name.textContent ?? "");
}

describe("FunctionsSection", () => {
  it("lists one line per function, none open, and opens and closes one in place", async () => {
    const { root } = mount({ "plugin.list": LIST, "permission.settings": PERMISSIONS });
    await settle();
    expect(rowNames(root)).toEqual(["Recherche web", "Fichiers"]);
    expect(root.textContent).toContain("1 activée sur 2");
    expect(row(root, "Recherche web").textContent).toContain("2 outils");
    expect(opened(root)).toBeNull();
    expect(row(root, "Recherche web").getAttribute("aria-expanded")).toBe("false");

    openLine(root, "Recherche web");
    expect(opened(root)).toBe("Recherche web");
    expect(row(root, "Recherche web").getAttribute("aria-expanded")).toBe("true");
    // Its network reaches the hosts its manifest names, in amber.
    expect(find(root, ".access .outside").textContent).toContain("api.search.brave.com");

    openLine(root, "Fichiers");
    expect(root.querySelectorAll(".card")).toHaveLength(1);
    expect(opened(root)).toBe("Fichiers");
    openLine(root, "Fichiers");
    expect(opened(root)).toBeNull();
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

    openLine(root, "Fichiers");
    expect(find(root, ".card").classList.contains("off")).toBe(true);

    publish(store, { type: "plugin.state", pluginId: "jarvis.websearch", state: { status: "failed", reason: "crashed" } });
    expect(find(root, ".item .help").dataset.tone).toBe("error");
    expect(find(root, ".item .help").textContent).toContain(texts.functions.failed);
  });

  it("switches a function from its line, and leaves its page closed", async () => {
    const { root, sent } = mount({ "plugin.list": LIST, "plugin.enable": { status: "accepted" } });
    await settle();
    const files = root.querySelectorAll(".item")[1];
    find<HTMLInputElement>(files, "input[role=switch]").click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "plugin.enable", pluginId: "jarvis.files" });
    expect(find<HTMLInputElement>(files, "input[role=switch]").checked).toBe(true);
    expect(opened(root)).toBeNull();
  });

  it("marks a switch pending with aria-disabled, and sends once while its move is on its way", async () => {
    let answer: (outcome: CommandOutcome) => void = () => {};
    const sent: Command[] = [];
    const send = vi.fn((command: Command): Promise<CommandOutcome> => {
      sent.push(command);
      if (command.type === "plugin.list") return Promise.resolve(LIST);
      if (command.type === "permission.settings") return Promise.resolve(PERMISSIONS);
      if (command.type === "plugin.enable") return new Promise((resolve) => (answer = resolve));
      return Promise.resolve({ status: "rejected", error: { code: "unavailable", command: command.type } });
    });
    const root = render(FunctionsSection, { hud: new HudStore({ now: () => 0 }).state, send, nav: { open: () => {} } });
    await settle();
    const moved = find<HTMLInputElement>(root.querySelectorAll(".item")[1], "input[role=switch]");
    moved.click();
    flushSync();
    expect(moved.getAttribute("aria-disabled")).toBe("true");
    expect(moved.hasAttribute("disabled")).toBe(false);
    moved.click();
    flushSync();
    expect(sent.filter((command) => command.type === "plugin.enable")).toHaveLength(1);
    answer({ status: "accepted" });
    await settle();
  });

  it("disables a plugin, keeps the core's answer, then follows plugin.state", async () => {
    const { root, sent, store } = mount({ "plugin.list": LIST, "plugin.disable": { status: "accepted" } });
    await settle();
    const web = (): HTMLInputElement => find<HTMLInputElement>(root, ".item input[role=switch]");
    web().click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "plugin.disable", pluginId: "jarvis.websearch" });
    expect(web().checked).toBe(false);

    publish(store, { type: "plugin.state", pluginId: "jarvis.websearch", state: { status: "starting" } });
    expect(web().checked).toBe(true);
    expect(row(root, "Recherche web").textContent).toContain(texts.functions.starting);
  });

  it("reads « démarrage… » as soon as the core accepts a switch turned on, then follows plugin.state", async () => {
    const { root, store } = mount({ "plugin.list": LIST, "plugin.enable": { status: "accepted" } });
    await settle();
    openLine(root, "Fichiers");
    find<HTMLInputElement>(root.querySelectorAll(".item")[1], "input[role=switch]").click();
    await settle();
    expect(find(root, ".card .meta").textContent).toContain(texts.functions.starting);
    expect(row(root, "Fichiers").textContent).toContain(texts.functions.starting);

    publish(store, { type: "plugin.state", pluginId: "jarvis.files", state: { status: "starting" } });
    publish(store, { type: "plugin.state", pluginId: "jarvis.files", state: { status: "running" } });
    expect(find(root, ".card .meta").textContent).toContain(texts.functions.on);
    // The switch says a function runs: the line does not.
    expect(row(root, "Fichiers").textContent).not.toContain(texts.functions.on);

    publish(store, { type: "plugin.state", pluginId: "jarvis.files", state: { status: "failed", reason: "exit 1" } });
    expect(find(root, ".card .meta").textContent).toContain(texts.functions.failed);
    expect(row(root, "Fichiers").textContent).toContain(texts.functions.failed);
  });

  it("opens the line of the function a link names, and scrolls to it", async () => {
    const scroll = vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(() => {});
    const store = new HudStore({ now: () => 0 });
    const { send } = core({ "plugin.list": LIST });
    const root = render(FunctionsSection, { hud: store.state, send, nav: { open: () => {} }, opened: "jarvis.files" });
    await settle();
    expect(opened(root)).toBe("Fichiers");
    expect(scroll.mock.contexts).toEqual([root.querySelectorAll(".item")[1]]);
    scroll.mockRestore();
  });

  it("keeps a clicked line in view when the one open above it closes", async () => {
    const scroll = vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(() => {});
    const { root } = mount({ "plugin.list": LIST });
    await settle();
    openLine(root, "Fichiers");
    await settle();
    expect(scroll.mock.contexts).toEqual([row(root, "Fichiers").closest(".row")]);
    expect(scroll.mock.calls).toEqual([[{ block: "nearest" }]]);
    scroll.mockRestore();
  });

  it("leaves the open line open when the same screen is asked for again", async () => {
    const { send } = core({ "plugin.list": LIST });
    const root = render(ScreenAgainFixture, { hud: new HudStore({ now: () => 0 }).state, send });
    await settle();
    openLine(root, "Fichiers");
    find<HTMLButtonElement>(root, "button.again").click();
    flushSync();
    expect(opened(root)).toBe("Fichiers");
  });

  it("puts the switch back and says why on its line when the core refuses", async () => {
    const { root } = mount({
      "plugin.list": LIST,
      "plugin.disable": { status: "rejected", error: { code: "unknown_plugin", pluginId: "jarvis.websearch" } },
    });
    await settle();
    const web = find<HTMLInputElement>(root, ".item input[role=switch]");
    web.click();
    await settle();
    expect(web.checked).toBe(true);
    expect(find(root, ".item").textContent).toContain("Cette fonction n'existe plus.");
  });

  it("names on the line what a plugin's switch turns on too, and turns them on with one command", async () => {
    const office = plugin("jarvis.office", "Bureautique", [], ["files"], [], { status: "disabled" });
    const study = plugin("jarvis.study", "Révisions", [], ["files"], [], { status: "disabled" });
    study.manifest.plugin.requires = ["jarvis.office"];
    const { root, sent } = mount({
      "plugin.list": { status: "plugins", plugins: [study, office] },
      "plugin.enable": { status: "accepted" },
    });
    await settle();
    expect(row(root, "Révisions").textContent).toContain("Active aussi : Bureautique");
    find<HTMLInputElement>(root, ".item input[role=switch]").click();
    await settle();
    expect(sent.filter((one) => one.type === "plugin.enable")).toEqual([
      { type: "plugin.enable", pluginId: "jarvis.study" },
    ]);
  });

  it("turns off a plugin others on need straight away, without asking first", async () => {
    const office = plugin("jarvis.office", "Bureautique", [], ["files"], []);
    const study = plugin("jarvis.study", "Révisions", [], ["files"], []);
    study.manifest.plugin.requires = ["jarvis.office"];
    const { root, sent } = mount({
      "plugin.list": { status: "plugins", plugins: [office, study] },
      "plugin.disable": { status: "accepted" },
    });
    await settle();
    const first = find<HTMLInputElement>(root, ".item input[role=switch]");
    first.click();
    await settle();
    expect(sent.filter((one) => one.type === "plugin.disable")).toEqual([
      { type: "plugin.disable", pluginId: "jarvis.office" },
    ]);
    expect(root.querySelector(".confirm")).toBeNull();
    expect(first.checked).toBe(false);
  });

  it("shows each tool's permission as its default and the rules give it", async () => {
    const { root } = mount({ "plugin.list": LIST, "permission.settings": PERMISSIONS });
    await settle();
    openLine(root, "Recherche web");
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
    openLine(root, "Recherche web");
    const group = find(root, '[role=group][aria-label="Lire une page web"]');
    button(group, "Demander").click();
    await settle();
    expect(sent.at(-1)).toEqual({
      type: "permission.update",
      settings: {
        ...SETTINGS,
        rules: [...SETTINGS.rules, { tool: "websearch.read", effect: "ask" }],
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
    openLine(root, "Recherche web");
    button(find(root, '[role=group][aria-label="Lire une page web"]'), "Jamais").click();
    await settle();
    expect(levelOf(root, "Lire une page web")).toBe("Toujours");
    expect(root.textContent).toContain("Jarvis refuse ce changement.");
  });

  it("says a permission refusal already shown in the new language", async () => {
    const { root } = mount({
      "plugin.list": LIST,
      "permission.settings": PERMISSIONS,
      "permission.update": { status: "rejected", error: { code: "invalid_argument", reason: "x" } },
    });
    await settle();
    openLine(root, "Recherche web");
    button(find(root, '[role=group][aria-label="Lire une page web"]'), "Jamais").click();
    await settle();
    const french = texts.permissions.refused.invalid;
    expect(root.textContent).toContain(french);

    try {
      setLanguage("en");
      flushSync();
      expect(root.textContent).toContain(texts.permissions.refused.invalid);
      expect(root.textContent).not.toContain(french);
    } finally {
      setLanguage("fr");
    }
  });

  it("asks before every tool of the plugin with one change", async () => {
    const { root, sent } = mount({
      "plugin.list": LIST,
      "permission.settings": PERMISSIONS,
      "permission.update": { status: "accepted" },
    });
    await settle();
    openLine(root, "Recherche web");
    button(root, "Tout demander").click();
    await settle();
    expect(sent.filter((command) => command.type === "permission.update")).toHaveLength(1);
    expect(levelOf(root, "Chercher sur le web")).toBe("Demander");
    expect(levelOf(root, "Lire une page web")).toBe("Demander");
  });

  it("marks a change as waiting without disabling the buttons, and sends no second one", async () => {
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
    openLine(root, "Recherche web");
    const never = button(find(root, '[role=group][aria-label="Lire une page web"]'), "Jamais");
    never.click();
    flushSync();
    // `disabled` would throw the focus to `<body>` as the button is pressed.
    expect(never.getAttribute("aria-disabled")).toBe("true");
    expect(never.hasAttribute("disabled")).toBe(false);
    never.click();
    flushSync();
    expect(sent.filter((command) => command.type === "permission.update")).toHaveLength(1);
    answer({ status: "accepted" });
    await settle();
  });

  it("reads the permissions again after a conflict, and says so", async () => {
    const newer: PermissionSettings = {
      ...SETTINGS,
      revision: 9,
      rules: [...SETTINGS.rules, { tool: "websearch.search", effect: "deny" }],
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
    openLine(root, "Recherche web");
    button(find(root, '[role=group][aria-label="Lire une page web"]'), "Jamais").click();
    await settle();
    await settle();
    expect(levelOf(root, "Chercher sur le web")).toBe("Jamais");
    expect(root.textContent).toContain("ont changé entre-temps");
  });

  it("says in one line that the functions are not there while the core lists none", async () => {
    const { root } = mount({});
    await settle();
    expect(find(root, "p.note").textContent).toBe("Les fonctions ne sont pas disponibles.");
    expect(root.querySelector("input[role=switch]")).toBeNull();
  });
});
