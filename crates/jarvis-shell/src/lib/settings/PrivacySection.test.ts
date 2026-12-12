// @vitest-environment happy-dom
// « Confidentialité » against a fake core (JAR-155): the model's address,
// the data folder, each plugin's right once the core lists them, and the
// ways to the screens that erase.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { PluginInfo } from "../protocol/PluginInfo";
import type { Navigator } from "../nav/navigator.svelte";
import { find, render } from "../ui/test/mount";
import PrivacySection from "./PrivacySection.svelte";

const PROFILES: CommandOutcome = {
  status: "profiles",
  profiles: [
    { name: "standard", kind: "standard", baseUrl: "http://127.0.0.1:8080", model: "m.gguf", mmproj: null, ctxSize: 32768, local: true },
  ],
  active: "standard",
};

function plugin(name: string, permissions: PluginInfo["manifest"]["plugin"]["permissions"]): PluginInfo {
  return {
    manifest: {
      plugin: { id: `jarvis.${name}`, name, description: "", version: "1.0.0", api: "1", defaultEnabled: true, permissions, hosts: [] },
      engine: null,
      front: null,
      interface: null,
      settings: [],
    },
    state: { status: "running" },
  };
}

function core(plugins: CommandOutcome | null, profiles: CommandOutcome = PROFILES): Send {
  return vi.fn(async (command: Command): Promise<CommandOutcome> => {
    switch (command.type) {
      case "profile.list":
        return profiles;
      case "permission.settings":
        return {
          status: "permission_settings",
          settings: { revision: 0, validation: "sensitive", rules: [], protectedFolders: [], forbiddenFolders: [] },
          dataFolder: "/home/lea/.local/share/jarvis",
        };
      default:
        return plugins ?? { status: "rejected", error: { code: "unavailable", command: command.type } };
    }
  });
}

async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

const nav = () => ({ open: vi.fn() }) as unknown as Navigator;

describe("PrivacySection", () => {
  it("says it is reading while the core has not answered", async () => {
    const waiting: Send = vi.fn(() => new Promise<CommandOutcome>(() => {}));
    const root = render(PrivacySection, { send: waiting, nav: nav() });
    await settle();
    expect(find(root, "[role=status]").textContent).toBe("Lecture…");
    expect(root.querySelector(".folder")).toBeNull();
  });

  it("says where the model runs and where the data is", async () => {
    const root = render(PrivacySection, { send: core(null), nav: nav() });
    await settle();
    expect(root.textContent).toContain("Le modèle tourne ici (127.0.0.1:8080)");
    expect(find(root, ".folder").textContent).toBe("/home/lea/.local/share/jarvis");
    expect(root.textContent).toContain("La liste des fonctions n'a pas pu être lue.");
  });

  it("names only the plugins that may go online once the core lists them", async () => {
    const listed: CommandOutcome = {
      status: "plugins",
      plugins: [plugin("Recherche web", ["network"]), plugin("Mail", ["mail"]), plugin("Fichiers", ["files"])],
    };
    const root = render(PrivacySection, { send: core(listed), nav: nav() });
    await settle();
    const rows = [...root.querySelectorAll("li")].map((li) => li.textContent?.replace(/\s+/g, " ").trim());
    expect(rows).toContain("Recherche web Passe par internet, sur demande");
    expect(rows).toContain("Mail Passe par internet, sur demande");
    expect(root.textContent).not.toContain("Fichiers");
  });

  it("names a model off this computer, in the lead too", async () => {
    const remote: CommandOutcome = {
      status: "profiles",
      profiles: [{ name: "far", kind: "standard", baseUrl: "https://llm.exemple.fr/", model: "m.gguf", mmproj: null, ctxSize: 32768, local: false }],
      active: "far",
    };
    const root = render(PrivacySection, { send: core(null, remote), nav: nav() });
    await settle();
    expect(root.textContent).toContain("hors de cet ordinateur, à llm.exemple.fr");
    expect(find(root, ".lead").textContent).toContain("tes demandes, vers le modèle ci-dessous");
  });

  it("opens the screens that erase memories and conversations", async () => {
    const navigator = nav();
    const root = render(PrivacySection, { send: core(null), nav: navigator });
    await settle();
    const buttons = [...root.querySelectorAll("button")];
    buttons.find((b) => b.textContent?.includes("Écoute et mémoire"))?.click();
    buttons.find((b) => b.textContent?.includes("historique"))?.click();
    expect(navigator.open).toHaveBeenCalledWith({ name: "settings", section: "listening" });
    expect(navigator.open).toHaveBeenCalledWith({ name: "history" });
  });
});
