// @vitest-environment happy-dom
// « Autorisations » against a fake core: a rule taken off, a
// folder forbidden, each sent whole on the core's revision; a conflict, a
// refusal, and validation turned off only once confirmed.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { PermissionSettings } from "../protocol/PermissionSettings";
import type { PluginInfo } from "../protocol/PluginInfo";
import type { ToolPolicy } from "../protocol/ToolPolicy";
import { find, render } from "../ui/test/mount";
import PermissionsSection from "./PermissionsSection.svelte";

const SETTINGS: PermissionSettings = {
  revision: 7,
  validation: "sensitive",
  rules: [
    { tool: "mail.send", argument: "/to", pattern: "paul@exemple.fr", effect: "allow" },
    { tool: "files.delete", argument: "/path", pattern: "/home/lea/brouillon[*].txt", effect: "allow" },
    { tool: "web.search", argument: null, pattern: null, effect: "allow" },
  ],
  protectedFolders: ["/etc", "/home/lea/.ssh"],
  forbiddenFolders: ["/home/lea/Banque"],
};
const DATA = "/home/lea/.local/share/jarvis";

const tool = (name: string, fr?: string): ToolPolicy => ({
  name,
  confirm: null,
  confirmWhen: null,
  readOnly: false,
  shallow: false,
  summary: null,
  ...(fr === undefined ? {} : { label: { en: name, fr } }),
  paths: [],
  alwaysAllowBy: null,
  untrustedOutput: false,
});

/** A plugin that names two of the rules' tools and leaves `files.delete` unnamed. */
const PLUGIN: PluginInfo = {
  manifest: {
    plugin: {
      id: "jarvis.x",
      name: "X",
      description: "Fait une chose.",
      version: "0.1.0",
      api: "1",
      defaultEnabled: true,
      permissions: [],
      hosts: [],
    },
    engine: {
      mcp: [],
      skills: null,
      hooks: [],
      tools: [tool("mail.send", "Envoyer un e-mail"), tool("web.search", "Chercher sur le web"), tool("files.delete")],
    },
    front: null,
    interface: null,
    settings: [],
  },
  state: { status: "running" },
};

type Answer = CommandOutcome | ((command: Command) => CommandOutcome);

/** A core that answers `permission.settings` with `listed`, then each update with the next of `updates`. */
function core(updates: Answer[], listed: PermissionSettings[] = [SETTINGS]): { send: Send; sent: Command[] } {
  const sent: Command[] = [];
  const send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    if (command.type === "plugin.list") return { status: "plugins", plugins: [PLUGIN] };
    if (command.type === "permission.settings") {
      const settings = listed.length > 1 ? (listed.shift() as PermissionSettings) : listed[0];
      return { status: "permission_settings", settings, dataFolder: DATA };
    }
    const answer = updates.shift() ?? { status: "accepted" };
    return typeof answer === "function" ? answer(command) : answer;
  });
  return { send, sent };
}

async function settle(): Promise<void> {
  for (let i = 0; i < 3; i += 1) {
    await new Promise((resolve) => setTimeout(resolve, 0));
    flushSync();
  }
}

/** The settings each `permission.update` sent. */
function updates(sent: Command[]): PermissionSettings[] {
  return sent.flatMap((command) => (command.type === "permission.update" ? [command.settings] : []));
}

function texts(root: HTMLElement, selector: string): string[] {
  return [...root.querySelectorAll(selector)].map((element) => element.textContent?.trim() ?? "");
}

function button(root: HTMLElement, label: string): HTMLButtonElement {
  return find(root, `button[aria-label="${label}"]`);
}

describe("PermissionsSection", () => {
  it("shows the rules by their value, the folders and the data folder", async () => {
    const root = render(PermissionsSection, { send: core([]).send });
    await settle();
    expect(texts(root, ".rules .title")).toEqual(["paul@exemple.fr", "/home/lea/brouillon*.txt", "Chercher sur le web"]);
    expect(texts(root, ".rules .detail")).toEqual([
      "Toujours autorisé · Envoyer un e-mail",
      "Toujours autorisé · files.delete",
      "Toujours autorisé · Tous les appels de cet outil",
    ]);
    expect(texts(root, ".path")).toEqual(["/home/lea/Banque", DATA, "/etc", "/home/lea/.ssh"]);
    expect(find<HTMLSelectElement>(root, "select").value).toBe("sensitive");
  });

  it("takes a rule off: the settings sent whole on the core's revision, the row gone", async () => {
    const { send, sent } = core([{ status: "accepted" }]);
    const root = render(PermissionsSection, { send });
    await settle();
    button(root, "Retirer la règle paul@exemple.fr").click();
    await settle();
    expect(updates(sent)).toEqual([{ ...SETTINGS, rules: SETTINGS.rules.slice(1) }]);
    expect(texts(root, ".rules .title")).toEqual(["/home/lea/brouillon*.txt", "Chercher sur le web"]);
    expect(find(root, "[role=status]").textContent).toContain("Règle retirée : paul@exemple.fr.");
    // The focus stays in the list, on the rule that took the place.
    expect(document.activeElement?.getAttribute("aria-label")).toBe("Retirer la règle /home/lea/brouillon*.txt");
  });

  it("marks a change that waits as waiting without disabling the button", async () => {
    let answer: (outcome: CommandOutcome) => void = () => {};
    const sent: Command[] = [];
    const send = vi.fn((command: Command): Promise<CommandOutcome> => {
      sent.push(command);
      if (command.type === "permission.settings") {
        return Promise.resolve({ status: "permission_settings", settings: SETTINGS, dataFolder: DATA });
      }
      return new Promise((resolve) => (answer = resolve));
    });
    const root = render(PermissionsSection, { send });
    await settle();
    const remove = button(root, "Retirer la règle paul@exemple.fr");
    remove.click();
    flushSync();
    // `disabled` would throw the focus to `<body>` as the button is pressed.
    expect(remove.getAttribute("aria-disabled")).toBe("true");
    expect(remove.hasAttribute("disabled")).toBe(false);
    remove.click();
    flushSync();
    expect(updates(sent)).toHaveLength(1);
    answer({ status: "accepted" });
    await settle();
  });

  it("forbids a folder typed in the field, then sends the next change on the next revision", async () => {
    const { send, sent } = core([{ status: "accepted" }, { status: "accepted" }]);
    const root = render(PermissionsSection, { send });
    await settle();
    const field = find<HTMLInputElement>(root, "form input");
    field.value = "  /home/lea/Santé ";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    find<HTMLFormElement>(root, "form").requestSubmit();
    await settle();
    expect(updates(sent)[0].forbiddenFolders).toEqual(["/home/lea/Banque", "/home/lea/Santé"]);
    expect(texts(root, ".path").slice(0, 2)).toEqual(["/home/lea/Banque", "/home/lea/Santé"]);
    expect(field.value).toBe("");

    button(root, "Retirer le dossier /home/lea/Banque").click();
    await settle();
    expect(updates(sent)[1]).toEqual({ ...SETTINGS, revision: 8, forbiddenFolders: ["/home/lea/Santé"] });
  });

  it("marks a folder being forbidden as waiting without disabling the button", async () => {
    let answer: (outcome: CommandOutcome) => void = () => {};
    const sent: Command[] = [];
    const send = vi.fn((command: Command): Promise<CommandOutcome> => {
      sent.push(command);
      if (command.type === "permission.settings") {
        return Promise.resolve({ status: "permission_settings", settings: SETTINGS, dataFolder: DATA });
      }
      return new Promise((resolve) => (answer = resolve));
    });
    const root = render(PermissionsSection, { send });
    await settle();
    const field = find<HTMLInputElement>(root, "form input");
    field.value = "/home/lea/Santé";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    const add = find<HTMLButtonElement>(root, "form button");
    find<HTMLFormElement>(root, "form").requestSubmit();
    flushSync();
    expect(add.getAttribute("aria-disabled")).toBe("true");
    expect(add.hasAttribute("disabled")).toBe(false);
    find<HTMLFormElement>(root, "form").requestSubmit();
    flushSync();
    expect(updates(sent)).toHaveLength(1);
    answer({ status: "accepted" });
    await settle();
  });

  it("sends no folder already forbidden", async () => {
    const { send, sent } = core([]);
    const root = render(PermissionsSection, { send });
    await settle();
    const field = find<HTMLInputElement>(root, "form input");
    field.value = "/home/lea/Banque";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    expect(find<HTMLButtonElement>(root, "form button").disabled).toBe(true);
    expect(find(root, "form").textContent).toContain("déjà interdit");
    expect(updates(sent)).toEqual([]);
  });

  it("reads the settings again after a conflict, and says so", async () => {
    const newer = { ...SETTINGS, revision: 9, rules: [...SETTINGS.rules, { tool: "mail.send", argument: "/to", pattern: "zoe@exemple.fr", effect: "allow" as const }] };
    const { send } = core([{ status: "rejected", error: { code: "conflict", current: 9 } }], [SETTINGS, newer]);
    const root = render(PermissionsSection, { send });
    await settle();
    button(root, "Retirer la règle paul@exemple.fr").click();
    await settle();
    expect(texts(root, ".rules .title")).toContain("zoe@exemple.fr");
    expect(texts(root, ".rules .title")).toContain("paul@exemple.fr");
    expect(find(root, "[role=status]").textContent).toContain("ont changé entre-temps");
  });

  it("puts the mode back and asks to reopen the page when the settings cannot be read again after a conflict", async () => {
    let reads = 0;
    const send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
      if (command.type === "permission.update") return { status: "rejected", error: { code: "conflict", current: 9 } };
      reads += 1;
      if (reads > 1) throw new Error("bridge down");
      return { status: "permission_settings", settings: SETTINGS, dataFolder: DATA };
    });
    const root = render(PermissionsSection, { send });
    await settle();
    const select = find<HTMLSelectElement>(root, "select");
    select.value = "all";
    select.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();
    expect(select.value).toBe("sensitive");
    expect(find(root, "[role=status]").textContent).toContain("rouvre cette page");
    expect(find<HTMLButtonElement>(root, ".rules li button").disabled).toBe(false);
  });

  it("closes the warning when turning validation off fails", async () => {
    const { send } = core([{ status: "rejected", error: { code: "invalid_argument", reason: "no" } }]);
    const root = render(PermissionsSection, { send });
    await settle();
    const select = find<HTMLSelectElement>(root, "select");
    select.value = "off";
    select.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();
    [...root.querySelectorAll("button")].find((b) => b.textContent?.includes("Couper les validations"))?.click();
    await settle();
    expect(root.querySelector("[role=alert]")).toBeNull();
    expect(select.value).toBe("sensitive");
  });

  it("keeps the rule the core refused to take off, and says it was refused", async () => {
    const { send } = core([{ status: "rejected", error: { code: "invalid_argument", reason: "a folder cannot be resolved" } }]);
    const root = render(PermissionsSection, { send });
    await settle();
    button(root, "Retirer la règle paul@exemple.fr").click();
    await settle();
    expect(texts(root, ".rules .title")).toHaveLength(3);
    expect(find(root, "[role=status]").textContent).toContain("Jarvis refuse ce changement.");
  });

  it("turns validation off only once the warning is confirmed", async () => {
    const { send, sent } = core([{ status: "accepted" }]);
    const root = render(PermissionsSection, { send });
    await settle();
    const select = find<HTMLSelectElement>(root, "select");
    select.value = "off";
    select.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();
    expect(updates(sent)).toEqual([]);
    expect(find(root, "[role=alert]").textContent).toContain("Jarvis agira sans te demander");

    [...root.querySelectorAll("button")].find((b) => b.textContent?.includes("Couper les validations"))?.click();
    await settle();
    expect(updates(sent)).toEqual([{ ...SETTINGS, validation: "off" }]);
    expect(root.querySelector("[role=alert]")).toBeNull();
  });

  it("puts the mode back when the warning is declined", async () => {
    const { send, sent } = core([]);
    const root = render(PermissionsSection, { send });
    await settle();
    const select = find<HTMLSelectElement>(root, "select");
    select.value = "off";
    select.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();
    [...root.querySelectorAll("button")].find((b) => b.textContent?.includes("Garder les validations"))?.click();
    await settle();
    expect(select.value).toBe("sensitive");
    expect(updates(sent)).toEqual([]);
  });

  it("sends another mode at once", async () => {
    const { send, sent } = core([{ status: "accepted" }]);
    const root = render(PermissionsSection, { send });
    await settle();
    const select = find<HTMLSelectElement>(root, "select");
    select.value = "all";
    select.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();
    expect(updates(sent)).toEqual([{ ...SETTINGS, validation: "all" }]);
  });
});
