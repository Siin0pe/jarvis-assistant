// @vitest-environment happy-dom
// « Confidentialité » against a fake core: the screens that erase, the
// folders opened by name, and the forbidden folders, each change sent whole
// on the core's revision; a conflict and a refusal.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { Navigator } from "../nav/navigator.svelte";
import type { PermissionSettings } from "../protocol/PermissionSettings";
import type { PluginInfo } from "../protocol/PluginInfo";
import { find, render } from "../ui/test/mount";
import PrivacySection from "./PrivacySection.svelte";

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
  const root = render(PrivacySection, { send, nav: navigator });
  return { root, sent };
}

/** The row's button whose name is `name`. */
function button(root: HTMLElement, name: string): HTMLButtonElement {
  const row = [...root.querySelectorAll("li")].find((li) => li.querySelector("span")?.textContent === name);
  const found = row?.querySelector("button");
  if (found === null || found === undefined) throw new Error(`no row ${name}`);
  return found;
}

const SETTINGS: PermissionSettings = {
  revision: 7,
  rules: [{ tool: "mail.send", effect: "allow" }],
  protectedFolders: ["/etc", "/home/lea/.ssh"],
  forbiddenFolders: ["/home/lea/Banque"],
  folderDeletion: false,
};
const DATA = "/home/lea/.local/share/jarvis";

type Answer = CommandOutcome | ((command: Command) => CommandOutcome);

/** A core that answers `permission.settings` with `listed`, then each update with the next of `updates`. */
function permissionCore(updates: Answer[], listed: PermissionSettings[] = [SETTINGS]): { send: Send; sent: Command[] } {
  const sent: Command[] = [];
  const send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    if (command.type === "permission.settings") {
      const settings = listed.length > 1 ? (listed.shift() as PermissionSettings) : listed[0];
      return { status: "permission_settings", settings, dataFolder: DATA };
    }
    if (command.type === "plugin.list") return { status: "plugins", plugins: [] };
    const answer = updates.shift() ?? { status: "accepted" };
    return typeof answer === "function" ? answer(command) : answer;
  });
  return { send, sent };
}

/** A core whose `permission.settings` answers, and whose updates wait for `answer`. */
function waitingCore(): { send: Send; sent: Command[]; answer: (outcome: CommandOutcome) => void } {
  const sent: Command[] = [];
  const held = { answer: (_: CommandOutcome) => {} };
  const send = vi.fn((command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    if (command.type === "permission.settings") {
      return Promise.resolve({ status: "permission_settings", settings: SETTINGS, dataFolder: DATA });
    }
    if (command.type === "plugin.list") return Promise.resolve({ status: "plugins", plugins: [] });
    return new Promise((resolve) => (held.answer = resolve));
  });
  return { send, sent, answer: (outcome) => held.answer(outcome) };
}

function permissionMount(send: Send): HTMLElement {
  return render(PrivacySection, { send, nav: nav() });
}

/** The settings each `permission.update` sent. */
function updates(sent: Command[]): PermissionSettings[] {
  return sent.flatMap((command) => (command.type === "permission.update" ? [command.settings] : []));
}

function paths(root: HTMLElement): string[] {
  return [...root.querySelectorAll(".path .title")].map((element) => element.textContent?.trim() ?? "");
}

function labelled(root: HTMLElement, label: string): HTMLButtonElement {
  return find(root, `button[aria-label="${label}"]`);
}

function type(root: HTMLElement, folder: string): HTMLInputElement {
  const field = find<HTMLInputElement>(root, "form input");
  field.value = folder;
  field.dispatchEvent(new Event("input", { bubbles: true }));
  flushSync();
  return field;
}

/** The status lines of the folders' changes: their own lines and the page's. */
function said(root: HTMLElement): string {
  return [...root.querySelectorAll(".access [role=status]")].map((line) => line.textContent).join("");
}

describe("PrivacySection", () => {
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
    expect(root.textContent).not.toContain("Jarvis n'a pas pu ouvrir le dossier.");
  });

  it("says when a folder did not open", async () => {
    const { root } = mount({});
    await settle();
    button(root, "Journaux").click();
    await settle();
    expect(find(root, "[role=alert]").textContent).toBe("Jarvis n'a pas pu ouvrir le dossier.");
  });

  it("scrolls to the folders Jarvis may reach once drawn, only when opened for them", async () => {
    const scroll = vi.spyOn(HTMLElement.prototype, "scrollIntoView").mockImplementation(() => {});
    try {
      const plain = permissionMount(permissionCore([]).send);
      await settle();
      expect(scroll).not.toHaveBeenCalled();
      plain.remove();
      render(PrivacySection, { send: permissionCore([]).send, nav: nav(), folders: true });
      expect(scroll).not.toHaveBeenCalled();
      await settle();
      expect(scroll).toHaveBeenCalledTimes(1);
      expect(scroll.mock.contexts[0]).toHaveProperty("className", expect.stringContaining("access"));
    } finally {
      scroll.mockRestore();
    }
  });

  it("lets Jarvis delete a filled folder only once the user turns it on", async () => {
    const { send, sent } = permissionCore([{ status: "accepted" }, { status: "rejected", error: { code: "unavailable", command: "permission.update" } }]);
    const root = permissionMount(send);
    await settle();
    const deletion = find<HTMLInputElement>(root, ".access input[role=switch]");
    const label = find(root, `label[for="${deletion.id}"]`);
    expect(label.textContent).toBe("Supprimer les dossiers remplis");
    expect(deletion.checked).toBe(false);

    deletion.click();
    await settle();
    expect(updates(sent)[0]).toEqual({ ...SETTINGS, folderDeletion: true });
    expect(deletion.checked).toBe(true);
    expect(said(root)).toContain("si tu confirmes");

    // Refused: the switch stays where the core has it.
    deletion.click();
    await settle();
    expect(updates(sent)[1].folderDeletion).toBe(false);
    expect(deletion.checked).toBe(true);
    // Why is said on the switch's own line.
    expect(deletion.closest(".row")?.querySelector("[role=status]")?.textContent).not.toBe("");
  });

  it("says a refused removal or addition on its own line", async () => {
    const refused: CommandOutcome = { status: "rejected", error: { code: "unavailable", command: "permission.update" } };
    const { send } = permissionCore([refused, refused]);
    const root = permissionMount(send);
    await settle();
    const status = (line: Element | null) => line?.querySelector("[role=status]")?.textContent?.trim() ?? "";

    labelled(root, "Retirer le dossier /home/lea/Banque").click();
    await settle();
    const removal = labelled(root, "Retirer le dossier /home/lea/Banque").closest(".row");
    expect(status(removal)).not.toBe("");

    type(root, "/home/lea/Photos");
    find<HTMLButtonElement>(root, "form button[type=submit]").click();
    await settle();
    expect(status(root.querySelector("form"))).not.toBe("");
    expect(status(removal)).toBe("");
  });

  it("shows the forbidden folders, Jarvis's data folder and the protected ones", async () => {
    const root = permissionMount(permissionCore([]).send);
    await settle();
    expect(paths(root)).toEqual(["/home/lea/Banque", DATA, "/etc", "/home/lea/.ssh"]);
  });

  it("forbids a folder typed in the field, then sends the next change on the next revision", async () => {
    const { send, sent } = permissionCore([{ status: "accepted" }, { status: "accepted" }]);
    const root = permissionMount(send);
    await settle();
    const field = type(root, "  /home/lea/Santé ");
    find<HTMLFormElement>(root, "form").requestSubmit();
    await settle();
    expect(updates(sent)[0]).toEqual({ ...SETTINGS, forbiddenFolders: ["/home/lea/Banque", "/home/lea/Santé"] });
    expect(paths(root).slice(0, 2)).toEqual(["/home/lea/Banque", "/home/lea/Santé"]);
    expect(field.value).toBe("");
    expect(said(root)).toContain("Dossier interdit : /home/lea/Santé.");

    labelled(root, "Retirer le dossier /home/lea/Banque").click();
    await settle();
    expect(updates(sent)[1]).toEqual({ ...SETTINGS, revision: 8, forbiddenFolders: ["/home/lea/Santé"] });
    // The focus stays in the list, on the folder that took the place.
    expect(document.activeElement?.getAttribute("aria-label")).toBe("Retirer le dossier /home/lea/Santé");
  });

  it("marks a folder being forbidden as waiting without disabling the button", async () => {
    const { send, sent, answer } = waitingCore();
    const root = permissionMount(send);
    await settle();
    type(root, "/home/lea/Santé");
    const add = find<HTMLButtonElement>(root, "form button");
    find<HTMLFormElement>(root, "form").requestSubmit();
    flushSync();
    // `disabled` would throw the focus to `<body>` as the button is pressed.
    expect(add.getAttribute("aria-disabled")).toBe("true");
    expect(add.hasAttribute("disabled")).toBe(false);
    find<HTMLFormElement>(root, "form").requestSubmit();
    flushSync();
    expect(updates(sent)).toHaveLength(1);
    answer({ status: "accepted" });
    await settle();
  });

  it("sends no folder already forbidden", async () => {
    const { send, sent } = permissionCore([]);
    const root = permissionMount(send);
    await settle();
    type(root, "/home/lea/Banque");
    expect(find<HTMLButtonElement>(root, "form button").disabled).toBe(true);
    expect(find(root, "form").textContent).toContain("déjà interdit");
    expect(updates(sent)).toEqual([]);
  });

  it("reads the settings again after a conflict, and says so", async () => {
    const newer = { ...SETTINGS, revision: 9, forbiddenFolders: [...SETTINGS.forbiddenFolders, "/home/lea/Impôts"] };
    const { send } = permissionCore([{ status: "rejected", error: { code: "conflict", current: 9 } }], [SETTINGS, newer]);
    const root = permissionMount(send);
    await settle();
    labelled(root, "Retirer le dossier /home/lea/Banque").click();
    await settle();
    await settle();
    expect(paths(root)).toContain("/home/lea/Impôts");
    expect(paths(root)).toContain("/home/lea/Banque");
    expect(said(root)).toContain("ont changé entre-temps");
  });

  it("asks to reopen the page when the settings cannot be read again after a conflict", async () => {
    let reads = 0;
    const send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
      if (command.type === "permission.update") return { status: "rejected", error: { code: "conflict", current: 9 } };
      reads += 1;
      if (reads > 1) throw new Error("bridge down");
      return { status: "permission_settings", settings: SETTINGS, dataFolder: DATA };
    });
    const root = permissionMount(send);
    await settle();
    labelled(root, "Retirer le dossier /home/lea/Banque").click();
    await settle();
    await settle();
    expect(paths(root)).toContain("/home/lea/Banque");
    expect(said(root)).toContain("rouvre cette page");
  });

  it("keeps the folder the core refused to take off, and says it was refused", async () => {
    const { send } = permissionCore([{ status: "rejected", error: { code: "invalid_argument", reason: "a folder cannot be resolved" } }]);
    const root = permissionMount(send);
    await settle();
    labelled(root, "Retirer le dossier /home/lea/Banque").click();
    await settle();
    expect(paths(root)[0]).toBe("/home/lea/Banque");
    expect(said(root)).toContain("Jarvis refuse ce changement.");
  });

  it("says when the folders cannot be read, and reads them again on « Réessayer »", async () => {
    let reads = 0;
    const send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
      reads += 1;
      if (command.type === "permission.settings" && reads > 1) {
        return { status: "permission_settings", settings: SETTINGS, dataFolder: DATA };
      }
      throw new Error("bridge down");
    });
    const root = permissionMount(send);
    await settle();
    expect(find(root, ".access [role=alert]").textContent).toBe("Jarvis n'a pas pu lire les autorisations.");
    find<HTMLButtonElement>(root, ".access button").click();
    await settle();
    expect(paths(root)[0]).toBe("/home/lea/Banque");
  });

  it("cites the data a function uses from its manifest's credit", async () => {
    const weather: PluginInfo = {
      manifest: {
        plugin: {
          id: "jarvis.weather",
          name: { en: "Météo", fr: "Météo" },
          description: { en: "Weather" },
          version: "0.1.2",
          api: "1",
          defaultEnabled: false,
          permissions: ["network", "notify"],
          hosts: [],
          requires: [],
          icon: "icon.svg",
        },
        engine: null,
        front: null,
        home: {
          line: true,
          credit: {
            text: { en: "Data: Open-Meteo.com (CC BY 4.0)", fr: "Données : Open-Meteo.com (CC BY 4.0)" },
            url: "https://open-meteo.com/",
          },
        },
        settings: [],
      },
      state: { status: "running" },
    };
    const { send } = core({
      "plugin.list": { status: "plugins", plugins: [weather] },
      "permission.settings": { status: "permission_settings", settings: SETTINGS, dataFolder: DATA },
    });
    const root = permissionMount(send);
    await settle();
    expect(root.textContent).toContain("Données utilisées");
    expect(root.textContent).toContain("Météo");
    const link = find<HTMLAnchorElement>(root, `a[href="https://open-meteo.com/"]`);
    expect(link.textContent?.trim()).toBe("Données : Open-Meteo.com (CC BY 4.0)");
  });
});
