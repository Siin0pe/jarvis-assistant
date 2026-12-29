// The name of what runs a tool: a plugin's, a linked account's or Jarvis's.
// The two ids the core writes come from the fixtures it wrote them in.
import { describe, expect, it } from "vitest";
import { loadFixture } from "./demo/fixtures";
import type { ConnectionInfo } from "./protocol/ConnectionInfo";
import pluginList from "./protocol/fixtures/outcomes/plugin.list.json";
import type { PluginInfo } from "./protocol/PluginInfo";
import { CORE_PLUGIN, ownerName } from "./tool-owner";

const PLUGINS = pluginList.plugins as unknown as PluginInfo[];
const ACCOUNT: ConnectionInfo = {
  connection: { kind: "online", id: "demo-calendar", name: "Google Agenda", url: "https://example.com", publisher: "Google" },
  state: { status: "connected", tools: [] },
};

/** The owner of `tool` in the calls of a fixture. */
async function ownerIn(fixture: string, tool: string): Promise<string> {
  const events = (await loadFixture(fixture)) ?? [];
  for (const { event } of events) if (event.type === "tool.call" && event.call.tool === tool) return event.call.pluginId;
  throw new Error(`no call of ${tool} in ${fixture}`);
}

describe("ownerName", () => {
  it("is a plugin's, from its manifest, with its language", () => {
    expect(ownerName("jarvis.reminders", PLUGINS, [], "fr")).toEqual({ text: "Rappels", lang: "en" });
  });

  it("is a linked account's, by the id the core gives its tools", async () => {
    const owner = await ownerIn("action_cards", "create_event");
    expect(ownerName(owner, PLUGINS, [ACCOUNT], "fr")).toEqual({ text: "Google Agenda" });
    expect(ownerName(owner, PLUGINS, [], "fr")).toBeNull();
  });

  it("is Jarvis's for the core's own tools", async () => {
    expect(await ownerIn("navigation", "ui.show")).toBe(CORE_PLUGIN);
    expect(ownerName(CORE_PLUGIN, [], [], "fr")).toEqual({ text: "Jarvis" });
  });

  it("is unknown for a plugin the core did not list", () => {
    expect(ownerName("jarvis.dev", PLUGINS, [ACCOUNT], "fr")).toBeNull();
  });
});
