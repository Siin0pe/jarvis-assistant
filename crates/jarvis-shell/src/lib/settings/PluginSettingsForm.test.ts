// @vitest-environment happy-dom
// A plugin's own settings: the field labels in the settings' language.
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { PluginId } from "../protocol/PluginId";
import type { SettingDecl } from "../protocol/SettingDecl";
import { find, render } from "../ui/test/mount";
import PluginSettingsForm from "./PluginSettingsForm.svelte";

const DECLS: SettingDecl[] = [
  {
    key: "address",
    label: { en: "E-mail address", fr: "Adresse mail" },
    kind: "text",
    options: [],
    default: null,
    required: true,
  },
];

async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
}

function form(language: "fr" | "en"): HTMLElement {
  const send: Send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
    if (command.type === "plugin.settings") {
      return { status: "plugin_settings", values: {}, secretsSet: [] };
    }
    return { status: "rejected", error: { code: "unavailable", command: command.type } };
  });
  return render(PluginSettingsForm, {
    pluginId: "jarvis.mail" as PluginId,
    decls: DECLS,
    language,
    send,
  });
}

describe("PluginSettingsForm", () => {
  it("shows a setting's label in the settings' language", async () => {
    const french = form("fr");
    await settle();
    expect(find(french, "label").textContent).toBe("Adresse mail");
    const english = form("en");
    await settle();
    expect(find(english, "label").textContent).toBe("E-mail address");
  });
});
