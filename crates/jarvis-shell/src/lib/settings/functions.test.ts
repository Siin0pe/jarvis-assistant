// @vitest-environment happy-dom
// What « Fonctions » reads from a plugin's manifest and state.
import { describe, expect, it } from "vitest";
import { setLanguage } from "../language.svelte";
import type { PluginInfo } from "../protocol/PluginInfo";
import type { PluginMeta } from "../protocol/PluginMeta";
import { accesses, alsoOn, isOn, isUsable, pluginRefusal, rowLine, stateLine } from "./functions";

const meta = (permissions: PluginMeta["permissions"], hosts: string[] = []): PluginMeta => ({
  id: "jarvis.x",
  name: { en: "X" },
  description: { en: "Fait une chose." },
  version: "0.1.0",
  api: "1",
  defaultEnabled: true,
  permissions,
  hosts,
  requires: [],
});

describe("accesses", () => {
  it("shows files, network, notifications and clipboard, granted or not", () => {
    expect(accesses(meta([])).map((a) => [a.title, a.value])).toEqual([
      ["Fichiers", "non"],
      ["Réseau", "non"],
      ["Notifications", "non"],
      ["Presse-papiers", "non"],
    ]);
  });

  it("names the hosts of a plugin that connects outside, or every site when it lists none, in amber", () => {
    const network = accesses(meta(["network"], ["api.search.brave.com"]))[1];
    expect(network).toMatchObject({ value: "api.search.brave.com", granted: true, outside: true });
    expect(accesses(meta(["network"]))[1]).toMatchObject({ value: "Tous les sites", outside: true });
    try {
      setLanguage("en");
      expect(accesses(meta(["network"]))[1]).toMatchObject({ title: "Network", value: "All sites" });
    } finally {
      setLanguage("fr");
    }
  });

  it("adds any other right the manifest declares, only the network leaving the computer", () => {
    const listed = accesses(meta(["files", "network", "screen", "conversation"]));
    expect(listed.map((a) => a.title)).toEqual([
      "Fichiers",
      "Réseau",
      "Notifications",
      "Presse-papiers",
      "Capture d'écran",
      "Conversation",
    ]);
    expect(listed[0]).toMatchObject({ value: "oui", outside: false });
    expect(listed[1]).toMatchObject({ value: "Tous les sites", outside: true });
    expect(listed[5]).toMatchObject({ value: "oui", outside: false });
    expect(listed.filter((one) => one.outside).map((one) => one.right)).toEqual(["network"]);
  });
});

describe("plugin state", () => {
  it("is on while running or on its way, off when disabled or failed", () => {
    expect(isOn({ status: "running" })).toBe(true);
    expect(isOn({ status: "starting" })).toBe(true);
    expect(isOn({ status: "restarting", attempt: 2 })).toBe(true);
    expect(isOn({ status: "needs_settings" })).toBe(true);
    expect(isOn({ status: "disabled" })).toBe(false);
    expect(isOn({ status: "failed", reason: "crash" })).toBe(false);
  });

  it("gives no tool while its required settings are empty", () => {
    expect(isUsable({ status: "needs_settings" })).toBe(false);
    expect(isUsable({ status: "disabled" })).toBe(false);
    expect(isUsable({ status: "starting" })).toBe(true);
    expect(stateLine({ status: "needs_settings" })).toEqual({ text: "activée, à configurer", problem: true });
  });

  it("names each state, a failure as a problem", () => {
    expect(stateLine({ status: "running" })).toEqual({ text: "activée", problem: false });
    expect(stateLine({ status: "disabled" })).toEqual({ text: "désactivée", problem: false });
    expect(stateLine({ status: "restarting", attempt: 2 })).toEqual({ text: "redémarrage…", problem: false });
    expect(stateLine({ status: "failed", reason: "crash" })).toEqual({
      text: "coupée après trois plantages",
      problem: true,
    });
  });

  it("explains a refusal", () => {
    expect(pluginRefusal({ code: "unknown_plugin", pluginId: "jarvis.x" })).toBe("Cette fonction n'existe plus.");
    expect(pluginRefusal({ code: "unavailable", command: "plugin.enable" })).toBe(
      "Cette fonction ne peut pas être coupée.",
    );
    expect(
      pluginRefusal({ code: "plugin_requirement_missing", pluginId: "jarvis.study", requires: "jarvis.office" }),
    ).toBe("Il manque une fonction dont celle-ci a besoin.");
    expect(pluginRefusal({ code: "plugin_requirement_cycle", pluginId: "jarvis.study" })).toBe(
      "Cette fonction ne peut pas démarrer : elle dépend d'elle-même.",
    );
  });
});

describe("a function's line", () => {
  const info = (tools: number): PluginInfo => ({
    manifest: {
      plugin: { ...meta([]), description: { en: "Reads the weather." } },
      engine: { mcp: [], skills: null, tools: Array.from({ length: tools }, () => null as never) },
      front: null,
      settings: [],
    },
    state: { status: "running" },
  });

  it("reads its number of tools, or what it does when it has none", () => {
    expect(rowLine(info(2), { status: "running" }, [])).toEqual({ text: "2 outils", problem: false });
    expect(rowLine(info(0), { status: "disabled" }, [])).toEqual({ text: "Reads the weather.", problem: false });
  });

  it("adds a problem, a start under way, and what turning it on turns on too", () => {
    expect(rowLine(info(1), { status: "starting" }, [])).toEqual({ text: "1 outil · démarrage…", problem: false });
    expect(rowLine(info(1), { status: "needs_settings" }, [])).toEqual({
      text: "1 outil · activée, à configurer",
      problem: true,
    });
    expect(rowLine(info(1), { status: "disabled" }, ["Bureautique"])).toEqual({
      text: "1 outil · Active aussi : Bureautique",
      problem: false,
    });
  });
});

describe("what a plugin needs", () => {
  const info = (id: string, name: string, requires: string[]): PluginInfo => ({
    manifest: {
      plugin: { ...meta([]), id, name: { en: name }, requires },
      engine: null,
      front: null,
      settings: [],
    },
    state: { status: "disabled" },
  });
  const files = info("jarvis.files", "Fichiers", []);
  const office = info("jarvis.office", "Bureautique", ["jarvis.files"]);
  const study = info("jarvis.study", "Révisions", ["jarvis.office"]);
  const mail = info("jarvis.mail", "Mail", []);
  const plugins = [files, office, study, mail];

  it("names the plugins its switch turns on too, those already on left out", () => {
    expect(alsoOn(study, plugins, () => false)).toEqual(["Fichiers", "Bureautique"]);
    expect(alsoOn(study, plugins, (one) => one === files)).toEqual(["Bureautique"]);
    expect(alsoOn(mail, plugins, () => false)).toEqual([]);
  });

  it("ends on a cycle", () => {
    const a = info("jarvis.a", "A", ["jarvis.b"]);
    const b = info("jarvis.b", "B", ["jarvis.a"]);
    expect(alsoOn(a, [a, b], () => false)).toEqual(["B"]);
  });
});
