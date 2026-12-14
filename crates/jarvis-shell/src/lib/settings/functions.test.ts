// What « Fonctions » reads from a plugin's manifest and state.
import { describe, expect, it } from "vitest";
import type { PluginInfo } from "../protocol/PluginInfo";
import type { PluginMeta } from "../protocol/PluginMeta";
import { accesses, alsoOff, alsoOn, filtered, isOn, pluginRefusal, stateLine } from "./functions";

const meta = (permissions: PluginMeta["permissions"], hosts: string[] = []): PluginMeta => ({
  id: "jarvis.x",
  name: "X",
  description: "Fait une chose.",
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
      ["Fichiers", "Non"],
      ["Réseau", "Non"],
      ["Notifications", "Non"],
      ["Presse-papiers", "Non"],
    ]);
  });

  it("names the hosts of a plugin that connects outside, in amber", () => {
    const network = accesses(meta(["network"], ["api.search.brave.com"]))[1];
    expect(network).toMatchObject({ value: "api.search.brave.com", granted: true, outside: true });
    expect(accesses(meta(["network"]))[1]).toMatchObject({ value: "Oui", outside: true });
  });

  it("adds any other right the manifest declares, mail and agenda as leaving the computer", () => {
    const listed = accesses(meta(["files", "screen", "mail"]));
    expect(listed.map((a) => a.title)).toEqual([
      "Fichiers",
      "Réseau",
      "Notifications",
      "Presse-papiers",
      "Capture d'écran",
      "Messagerie",
    ]);
    expect(listed[0]).toMatchObject({ value: "Oui", outside: false });
    expect(listed[5]).toMatchObject({ value: "Oui", outside: true });
  });
});

describe("plugin state", () => {
  it("is on while running or on its way, off when disabled or failed", () => {
    expect(isOn({ status: "running" })).toBe(true);
    expect(isOn({ status: "starting" })).toBe(true);
    expect(isOn({ status: "restarting", attempt: 2 })).toBe(true);
    expect(isOn({ status: "disabled" })).toBe(false);
    expect(isOn({ status: "failed", reason: "crash" })).toBe(false);
  });

  it("names each state, a failure as a problem", () => {
    expect(stateLine({ status: "running" })).toEqual({ text: "Activée", problem: false });
    expect(stateLine({ status: "disabled" })).toEqual({ text: "Désactivée", problem: false });
    expect(stateLine({ status: "restarting", attempt: 2 })).toEqual({ text: "Redémarrage…", problem: false });
    expect(stateLine({ status: "failed", reason: "crash" })).toEqual({
      text: "Coupée après trois plantages.",
      problem: true,
    });
  });

  it("filters by state", () => {
    const info = (status: PluginInfo["state"]) => ({ state: status }) as PluginInfo;
    const plugins = [info({ status: "running" }), info({ status: "disabled" }), info({ status: "failed", reason: "x" })];
    const stateOf = (one: PluginInfo) => one.state;
    expect(filtered(plugins, "all", stateOf)).toHaveLength(3);
    expect(filtered(plugins, "on", stateOf)).toEqual([plugins[0]]);
    expect(filtered(plugins, "off", stateOf)).toEqual([plugins[1], plugins[2]]);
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

describe("what a plugin needs", () => {
  const info = (id: string, name: string, requires: string[]): PluginInfo => ({
    manifest: {
      plugin: { ...meta([]), id, name, requires },
      engine: null,
      front: null,
      interface: null,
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

  it("names the plugins on that turning it off turns off", () => {
    expect(alsoOff(files, plugins, () => true)).toEqual(["Bureautique", "Révisions"]);
    expect(alsoOff(files, plugins, (one) => one !== study)).toEqual(["Bureautique"]);
    expect(alsoOff(study, plugins, () => true)).toEqual([]);
  });

  it("ends on a cycle", () => {
    const a = info("jarvis.a", "A", ["jarvis.b"]);
    const b = info("jarvis.b", "B", ["jarvis.a"]);
    expect(alsoOn(a, [a, b], () => false)).toEqual(["B"]);
    expect(alsoOff(a, [a, b], () => true)).toEqual(["B"]);
  });
});
