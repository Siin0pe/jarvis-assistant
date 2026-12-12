// What « Fonctions » reads from a plugin's manifest and state (JAR-154).
import { describe, expect, it } from "vitest";
import type { PluginMeta } from "../protocol/PluginMeta";
import { isOn, pluginRefusal, reach, stateLine } from "./functions";

const meta = (permissions: PluginMeta["permissions"], hosts: string[] = []): PluginMeta => ({
  id: "jarvis.x",
  name: "X",
  description: "Fait une chose.",
  version: "0.1.0",
  api: "1",
  defaultEnabled: true,
  permissions,
  hosts,
});

describe("reach", () => {
  it("names the hosts of a plugin that connects outside, in amber", () => {
    expect(reach(meta(["network"], ["api.search.brave.com"]))).toEqual({
      text: "Se connecte à api.search.brave.com",
      outside: true,
    });
  });

  it("says internet when the network right names no host, and adds the local rights", () => {
    expect(reach(meta(["network", "files"]))).toEqual({
      text: "Se connecte à internet, et accède à tes fichiers, hors dossiers protégés",
      outside: true,
    });
  });

  it("marks only what a plugin without the network right reaches on the computer", () => {
    expect(reach(meta(["office"]))).toEqual({ text: "Accède à Word, PowerPoint et Excel", outside: false });
    // Nothing goes out and nothing is reached: no line (JAR-333).
    expect(reach(meta([]))).toEqual({ text: null, outside: false });
  });

  it("says a plugin with the mail or agenda right goes through internet (spec §5, principle 5)", () => {
    expect(reach(meta(["mail"]))).toEqual({ text: "Se connecte à internet", outside: true });
    expect(reach(meta(["agenda"]))).toEqual({ text: "Se connecte à internet", outside: true });
  });

  it("keeps the other rights on this computer beside a right that goes online", () => {
    expect(reach(meta(["agenda", "files"]))).toEqual({
      text: "Se connecte à internet, et accède à tes fichiers, hors dossiers protégés",
      outside: true,
    });
    expect(reach(meta(["network", "mail"]))).toEqual({ text: "Se connecte à internet", outside: true });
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

  it("says nothing of a plain on or off, and names a failure as a problem", () => {
    expect(stateLine({ status: "running" })).toBeNull();
    expect(stateLine({ status: "disabled" })).toBeNull();
    expect(stateLine({ status: "restarting", attempt: 2 })).toEqual({ text: "Redémarrage, essai 2 sur 3", problem: false });
    expect(stateLine({ status: "failed", reason: "crash" })).toEqual({
      text: "Coupée après trois plantages : crash",
      problem: true,
    });
  });

  it("explains a refusal", () => {
    expect(pluginRefusal({ code: "unknown_plugin", pluginId: "jarvis.x" })).toBe("Cette fonction n'existe plus.");
    expect(pluginRefusal({ code: "unavailable", command: "plugin.enable" })).toBe(
      "Jarvis ne sait pas encore couper une fonction : cela arrive avec le plugin hôte.",
    );
  });
});
