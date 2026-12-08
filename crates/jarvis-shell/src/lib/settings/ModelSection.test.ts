// @vitest-environment happy-dom
// The model section against a fake core (JAR-150): the list, a switch the
// core accepts and then reports, and a switch it refuses.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { Event } from "../protocol/Event";
import type { ModelProfile } from "../protocol/ModelProfile";
import { HudStore } from "../stores/hud.svelte";
import { find, render } from "../ui/test/mount";
import ModelSection from "./ModelSection.svelte";

const profile = (name: string, kind: ModelProfile["kind"], model: string): ModelProfile => ({
  name,
  kind,
  baseUrl: "http://127.0.0.1:8080",
  model,
  mmproj: null,
  ctxSize: 32768,
  local: true,
});

const LIST: CommandOutcome = {
  status: "profiles",
  profiles: [profile("standard", "standard", "big.gguf"), profile("light", "light", "small.gguf")],
  active: "standard",
};

/** A core that answers `profile.list` with `LIST` and `profile.select` with `select`. */
function core(select: CommandOutcome | Error): { send: Send; sent: Command[] } {
  const sent: Command[] = [];
  const send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    if (command.type === "profile.list") return LIST;
    if (select instanceof Error) throw select;
    return select;
  });
  return { send, sent };
}

/** Lets the fake core answer, then draws. */
async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

function publisher(store: HudStore): (event: Event) => void {
  let seq = 0;
  return (event) => {
    seq += 1;
    store.receive({ seq, tsMs: seq, turnId: null, event });
    flushSync();
  };
}

function radios(root: HTMLElement): Record<string, boolean> {
  return Object.fromEntries([...root.querySelectorAll<HTMLInputElement>("input[type=radio]")].map((r) => [r.value, r.checked]));
}

/** The card's badge text, or `""` without one. */
function badge(root: HTMLElement, value: string): string {
  return find(root, `input[value="${value}"]`).closest("label")?.querySelector(".aside")?.textContent?.trim() ?? "";
}

describe("ModelSection", () => {
  it("lists the profiles as radio cards, the active one checked and badged", async () => {
    const store = new HudStore({ now: () => 0 });
    const root = render(ModelSection, { hud: store.state, send: core({ status: "accepted" }).send });
    await settle();
    expect(radios(root)).toEqual({ standard: true, light: false });
    expect([badge(root, "standard"), badge(root, "light")]).toEqual(["Actif", ""]);
    expect(find(root, "fieldset").textContent).toContain("Modèle plus petit, plus rapide");
  });

  it("selects a profile, shows the restart, then follows profile.changed", async () => {
    const store = new HudStore({ now: () => 0 });
    const publish = publisher(store);
    const { send, sent } = core({ status: "accepted" });
    const root = render(ModelSection, { hud: store.state, send });
    await settle();

    find<HTMLInputElement>(root, 'input[value="light"]').click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "profile.select", profile: "light" });
    expect([badge(root, "standard"), badge(root, "light")]).toEqual(["Actif", "En cours"]);

    publish({ type: "model.health", health: { state: "starting" } });
    expect(root.textContent).toContain("Le modèle redémarre…");
    expect(root.querySelector("[role=progressbar]")).not.toBeNull();

    publish({ type: "model.health", health: { state: "ready" } });
    publish({ type: "profile.changed", profile: "light" });
    expect(radios(root)).toEqual({ standard: false, light: true });
    expect([badge(root, "standard"), badge(root, "light")]).toEqual(["", "Actif"]);
    expect(root.textContent).not.toContain("Le modèle redémarre…");
  });

  it("ends the wait when a switch fails and the core starts the previous profile again", async () => {
    const store = new HudStore({ now: () => 0 });
    const publish = publisher(store);
    const root = render(ModelSection, { hud: store.state, send: core({ status: "accepted" }).send });
    await settle();
    publish({ type: "model.health", health: { state: "ready" } });
    find<HTMLInputElement>(root, 'input[value="light"]').click();
    await settle();
    expect(badge(root, "light")).toBe("En cours");

    // `ProfileManager::switch` on failure: a restart, back on the previous
    // profile, and a notice; no `profile.changed`.
    publish({ type: "model.health", health: { state: "starting" } });
    expect(badge(root, "light")).toBe("En cours");
    publish({ type: "model.health", health: { state: "ready" } });
    expect(radios(root)).toEqual({ standard: true, light: false });
    expect([badge(root, "standard"), badge(root, "light")]).toEqual(["Actif", ""]);
  });

  it("moves the choice with the arrow keys without switching, and applies it on Enter", async () => {
    const store = new HudStore({ now: () => 0 });
    const { send, sent } = core({ status: "accepted" });
    const root = render(ModelSection, { hud: store.state, send });
    await settle();
    const light = find<HTMLInputElement>(root, 'input[value="light"]');

    // What a browser does on ArrowDown: the key, then the next radio checked.
    light.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    light.checked = true;
    light.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();
    expect(sent.filter((c) => c.type === "profile.select")).toEqual([]);
    expect(find(root, ".apply button").textContent?.trim()).toBe("Utiliser ce modèle");

    light.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await settle();
    expect(sent.filter((c) => c.type === "profile.select")).toEqual([{ type: "profile.select", profile: "light" }]);
    expect(badge(root, "light")).toBe("En cours");
    expect(root.querySelector(".apply")).toBeNull();
  });

  it("puts the choice back and says why when the core refuses", async () => {
    const store = new HudStore({ now: () => 0 });
    const root = render(ModelSection, {
      hud: store.state,
      send: core({ status: "rejected", error: { code: "invalid_argument", reason: "a model switch is already running" } }).send,
    });
    await settle();

    find<HTMLInputElement>(root, 'input[value="light"]').click();
    await settle();
    expect(radios(root)).toEqual({ standard: true, light: false });
    expect([badge(root, "standard"), badge(root, "light")]).toEqual(["Actif", ""]);
    expect(find(root, "[role=status].live").textContent).toContain("Un changement de modèle est déjà en cours.");
  });

  it("puts the choice back when the core cannot be reached", async () => {
    const store = new HudStore({ now: () => 0 });
    const root = render(ModelSection, { hud: store.state, send: core(new Error("not in Tauri")).send });
    await settle();
    find<HTMLInputElement>(root, 'input[value="light"]').click();
    await settle();
    expect(radios(root)).toEqual({ standard: true, light: false });
    expect(root.textContent).toContain("Jarvis ne répond pas");
  });

  it("shows the graphics memory only once telemetry knows it", async () => {
    const store = new HudStore({ now: () => 0 });
    const publish = publisher(store);
    const root = render(ModelSection, { hud: store.state, send: core({ status: "accepted" }).send });
    await settle();
    expect(root.textContent).not.toContain("Mémoire graphique");
    const tick = { gpuPercent: null, tokensPerSecond: null, lastFirstWordMs: null, cpuPercent: null, lastFirstTokenMs: null, contextUsedTokens: 0, contextMaxTokens: 32768 };
    publish({ type: "telemetry.tick", vramUsedMib: null, vramTotalMib: 24576, ...tick });
    expect(root.textContent).not.toContain("Mémoire graphique");
    publish({ type: "telemetry.tick", vramUsedMib: 14540, vramTotalMib: 24576, ...tick });
    expect(root.textContent).toContain("Mémoire graphique utilisée : 14,2 Go sur 24");
  });

  it("says when the profiles cannot be read, and reads them again on demand", async () => {
    const store = new HudStore({ now: () => 0 });
    let answer: CommandOutcome = { status: "rejected", error: { code: "unavailable", command: "profile.list" } };
    const send: Send = async () => answer;
    const root = render(ModelSection, { hud: store.state, send });
    await settle();
    expect(find(root, "[role=alert]").textContent).toBe("Les profils n'ont pas pu être lus.");
    answer = LIST;
    find(root, "button").click();
    await settle();
    expect(radios(root)).toEqual({ standard: true, light: false });
  });
});
