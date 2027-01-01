// @vitest-environment happy-dom
// « Mises à jour » against a fake core: the version that runs,
// each state of `update.state`, the two commands, the automatic check and
// the releases' link.

import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { CoreSettings } from "../protocol/CoreSettings";
import type { UpdateState } from "../protocol/UpdateState";
import { HudStore } from "../stores/hud.svelte";
import { settings } from "../stores/test/settings";
import { find, render } from "../ui/test/mount";
import UpdatesSection from "./UpdatesSection.svelte";

const ACCEPTED: CommandOutcome = { status: "accepted" };

/** A core that answers `settings.get` with `SETTINGS` and the rest with `answer`. */
function core(answer: CommandOutcome = ACCEPTED): { send: Send; sent: Command[] } {
  const sent: Command[] = [];
  const send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    if (command.type === "settings.get") return { status: "settings", settings: SETTINGS };
    return answer;
  });
  return { send, sent };
}

const SETTINGS: CoreSettings = settings();

/** Lets the fake core answer, then draws. */
async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

/** A store on the version 0.1.0, with `update` as the core last published it. */
function hud(update: UpdateState | null = null): HudStore {
  const store = new HudStore({ now: () => 0 });
  store.state.version = "0.1.0";
  store.state.update = update;
  return store;
}

const READY: UpdateState = {
  phase: "ready",
  version: "0.2.0",
  notes: "## Nouveautés\n- Les pièces jointes arrivent\n- L'orbe se cache\n\nLe modèle ne change pas.",
  sizeBytes: 84_000_000,
};

describe("UpdatesSection", () => {
  it("says which version runs and that Jarvis is up to date, then checks again", async () => {
    const checked = new Date(2026, 11, 1, 9, 42).getTime();
    const store = hud({ phase: "up_to_date", checkedAtMs: checked });
    const { send, sent } = core();
    const root = render(UpdatesSection, { hud: store.state, send });
    await settle();

    expect(root.textContent).toContain("Version 0.1.0");
    expect(root.textContent).toContain("Jarvis est à jour.");
    expect(root.textContent).toContain("Dernière vérification : 1 décembre 2026 à 09:42.");
    find(root, "button").click();
    await settle();
    expect(sent).toContainEqual({ type: "update.check" });
  });

  it("shows the check running, without offering another one", async () => {
    const root = render(UpdatesSection, { hud: hud({ phase: "checking" }).state, send: core().send });
    await settle();
    expect(root.textContent).toContain("Recherche de mises à jour…");
    expect(root.querySelector("[role=progressbar]")).not.toBeNull();
    expect([...root.querySelectorAll("button")].map((b) => b.textContent?.trim())).not.toContain(
      "Vérifier les mises à jour",
    );
  });

  it("shows the bytes of a download, in a bar with words", async () => {
    const store = hud({ phase: "downloading", version: "0.2.0", doneBytes: 20_000_000, totalBytes: 84_000_000 });
    const root = render(UpdatesSection, { hud: store.state, send: core().send });
    await settle();
    expect(root.textContent).toContain("Téléchargement de la version 0.2.0…");
    expect(root.textContent).toContain("20 Mo sur 84 Mo");
    expect(find(root, "[role=progressbar]").getAttribute("aria-valuenow")).toBe("24");
    expect([...root.querySelectorAll("button")].map((b) => b.textContent?.trim())).not.toContain(
      "Vérifier les mises à jour",
    );
  });

  it("shows the ready card with its size, its notes and its install button", async () => {
    const root = render(UpdatesSection, { hud: hud(READY).state, send: core().send });
    await settle();
    expect(root.textContent).toContain("Version 0.2.0 prête");
    expect(root.textContent).toContain("84 Mo");
    expect(root.textContent).toContain("Les pièces jointes arrivent");
    expect(root.textContent).toContain("Le modèle ne change pas.");
    expect(find(root, ".check .title").textContent).toBe("Version 0.2.0 prête");
  });

  it("sends update.install and waits, its button out of use until the app restarts", async () => {
    const { send, sent } = core();
    const root = render(UpdatesSection, { hud: hud(READY).state, send });
    await settle();

    const install = [...root.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Redémarrer et installer");
    install?.click();
    await settle();
    expect(sent).toContainEqual({ type: "update.install" });
    expect(install?.textContent?.trim()).toBe("Installation…");
    expect(install?.getAttribute("aria-disabled")).toBe("true");
  });

  it("says a check failed and what to do, and offers another", async () => {
    const store = hud({ phase: "failed", reason: "HTTP status 404" });
    const { send, sent } = core();
    const root = render(UpdatesSection, { hud: store.state, send });
    await settle();
    expect(root.textContent).toContain("La mise à jour a échoué");
    expect(root.textContent).toContain("Vérifie ta connexion, puis réessaie.");
    expect(root.textContent).not.toContain("HTTP status 404");
    find(root, "button").click();
    await settle();
    expect(sent).toContainEqual({ type: "update.check" });
  });

  it("says a build that cannot update itself, without offering a check", async () => {
    const store = hud({ phase: "unavailable", reason: "no update key" });
    const root = render(UpdatesSection, { hud: store.state, send: core().send });
    await settle();
    expect(root.textContent).toContain("Cette version de Jarvis ne peut pas se mettre à jour");
    expect(root.textContent).not.toContain("no update key");
    expect([...root.querySelectorAll("button")]).toHaveLength(0);
  });

  it("shows the notes of a version just installed", async () => {
    const store = hud({ phase: "installed", version: "0.1.0", notes: "- Le nouvel orbe" });
    const root = render(UpdatesSection, { hud: store.state, send: core().send });
    await settle();
    expect(root.textContent).toContain("Version 0.1.0 installée");
    expect(root.textContent).toContain("Le nouvel orbe");
  });

  it("renders the notes as text, never as markup", async () => {
    const store = hud({
      phase: "ready",
      version: "0.2.0",
      notes: "<b>gras</b> <script>alert(1)</script>",
      sizeBytes: null,
    });
    const root = render(UpdatesSection, { hud: store.state, send: core().send });
    await settle();
    expect(root.querySelector("b")).toBeNull();
    expect(root.querySelector("script")).toBeNull();
    expect(root.textContent).toContain("<b>gras</b>");
  });

  it("links to the project's releases", async () => {
    const root = render(UpdatesSection, { hud: hud().state, send: core().send });
    await settle();
    const link = find<HTMLAnchorElement>(root, "a");
    expect(link.href).toBe("https://github.com/Siin0pe/jarvis-assistant/releases");
    expect(link.textContent?.trim()).toBe("Voir toutes les versions");
  });

  it("sends the automatic check with the settings' revision, then reads them again", async () => {
    const store = hud({ phase: "up_to_date", checkedAtMs: null });
    store.state.settings = SETTINGS;
    const { send, sent } = core();
    const root = render(UpdatesSection, { hud: store.state, send });
    await settle();

    const box = find<HTMLInputElement>(root, "input[type=checkbox]");
    expect(box.checked).toBe(true);
    box.checked = false;
    box.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();

    expect(sent).toContainEqual({
      type: "settings.update",
      settings: { ...SETTINGS, autoUpdateCheck: false },
    });
    expect(sent.filter((c) => c.type === "settings.get")).toHaveLength(2);
  });

  it("sends the automatic check once while it is on its way", async () => {
    const sent: Command[] = [];
    const send: Send = (command) => {
      sent.push(command);
      if (command.type === "settings.get") return Promise.resolve({ status: "settings", settings: SETTINGS });
      return new Promise(() => {});
    };
    const root = render(UpdatesSection, { hud: hud().state, send });
    await settle();

    const box = find<HTMLInputElement>(root, "input[type=checkbox]");
    box.click();
    await settle();
    box.click();
    await settle();

    expect(sent.filter((c) => c.type === "settings.update")).toHaveLength(1);
    expect(box.getAttribute("aria-disabled")).toBe("true");
  });

  it("waits for the settings read after a conflict before another press", async () => {
    const sent: Command[] = [];
    const send: Send = (command) => {
      sent.push(command);
      if (command.type !== "settings.get") {
        return Promise.resolve({ status: "rejected", error: { code: "conflict", current: 2 } });
      }
      const reads = sent.filter((c) => c.type === "settings.get").length;
      return reads === 1 ? Promise.resolve({ status: "settings", settings: SETTINGS }) : new Promise(() => {});
    };
    const root = render(UpdatesSection, { hud: hud().state, send });
    await settle();

    const box = find<HTMLInputElement>(root, "input[type=checkbox]");
    box.click();
    await settle();
    box.click();
    await settle();

    expect(sent.filter((c) => c.type === "settings.update")).toHaveLength(1);
  });

  it("puts the switch back and says why when the settings are refused", async () => {
    const store = hud({ phase: "up_to_date", checkedAtMs: null });
    store.state.settings = SETTINGS;
    const { send } = core({ status: "rejected", error: { code: "conflict", current: 2 } });
    const root = render(UpdatesSection, { hud: store.state, send });
    await settle();

    const box = find<HTMLInputElement>(root, "input[type=checkbox]");
    box.checked = false;
    box.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();

    expect(find<HTMLInputElement>(root, "input[type=checkbox]").checked).toBe(true);
    expect(find(root, ".options [role=status]").textContent).toContain("changé entre-temps");
  });

  it("says when the settings cannot be read", async () => {
    const send: Send = async () => ({ status: "rejected", error: { code: "unavailable", command: "settings.get" } });
    const root = render(UpdatesSection, { hud: hud().state, send });
    await settle();
    expect(find(root, "[role=alert]").textContent).toBe("Jarvis n'a pas pu lire les options.");
  });
});
