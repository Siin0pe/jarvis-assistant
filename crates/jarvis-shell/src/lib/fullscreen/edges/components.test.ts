// @vitest-environment happy-dom
// The header, the chips and the telemetry as rendered: what a screen reader
// is told, and what each control calls.
import type { ComponentProps } from "svelte";
import { describe, expect, it, vi } from "vitest";
import { find, render } from "../../ui/test/mount";
import FunctionChips from "./FunctionChips.svelte";
import Header from "./Header.svelte";
import Telemetry from "./Telemetry.svelte";

const AT = new Date(2026, 11, 1, 9, 42).getTime();
const clock = { now: () => AT };

/** The header at rest, with `props` changed. */
function header(props: Partial<ComponentProps<typeof Header>> = {}): HTMLElement {
  return render(Header, {
    lang: "fr",
    model: null,
    reachingOut: [],
    wallClock: clock,
    onsettings: () => {},
    onhistory: () => {},
    ...props,
  });
}

describe("Header", () => {
  it("says nothing leaves the computer when no plugin may reach the Internet", () => {
    const root = header();
    expect(find(root, ".tagline").textContent).toBe("Modèle local, rien ne quitte cet ordinateur");
    // The live region is there, empty, so a later state is announced.
    expect(find(root, "[role=status]").textContent?.trim()).toBe("");
    expect(find(root, "time").getAttribute("datetime")).toBe("2026-12-01T09:42");
    expect(find(root, ".time").textContent).toBe("09:42");
    expect(find(root, ".date").textContent).toBe("Mardi 1 décembre");
  });

  it("names the plugins that may send data out", () => {
    const root = header({ reachingOut: ["Web", "E-mails"] });
    expect(find(root, ".tagline").textContent).toBe(
      "Modèle local ; Web et E-mails peuvent envoyer des données sur Internet",
    );
  });

  it("claims nothing about what leaves when the plugins are unknown", () => {
    expect(find(header({ reachingOut: null }), ".tagline").textContent).toBe("Modèle local");
  });

  it("shows the model starting, and a failure with its reason", () => {
    const starting = header({ model: { state: "starting" } });
    expect(find(starting, "[role=status]").textContent?.trim()).toBe("Le modèle démarre");
    const down = header({ model: { state: "down", reason: "llama-server exited" } });
    expect(find(down, "[role=status] .model").classList).toContain("danger");
    expect(find(down, ".reason").textContent).toBe("llama-server exited");
  });

  it("has no « Réduire » button, and keeps both corner actions in its place", () => {
    const root = header();
    const buttons = [...root.querySelectorAll("button")];
    expect(buttons.map((b) => b.getAttribute("aria-label"))).toEqual(["Réglages", "Historique"]);
    expect(root.textContent).not.toContain("Réduire");
  });

  it("opens the settings and the history from its corner", () => {
    const onsettings = vi.fn();
    const onhistory = vi.fn();
    const root = header({ onsettings, onhistory });
    find<HTMLButtonElement>(root, 'button[aria-label="Réglages"]').click();
    find<HTMLButtonElement>(root, 'button[aria-label="Historique"]').click();
    expect(onsettings).toHaveBeenCalledTimes(1);
    expect(onhistory).toHaveBeenCalledTimes(1);
  });

  it("names each corner action in a tooltip and lets the keyboard reach it", () => {
    const root = header();
    const settings = find<HTMLButtonElement>(root, 'button[aria-label="Réglages"]');
    const history = find<HTMLButtonElement>(root, 'button[aria-label="Historique"]');
    expect([settings, history].map((b) => b.querySelector(".tooltip")?.textContent)).toEqual([
      "Réglages",
      "Historique",
    ]);
    settings.focus();
    expect(document.activeElement).toBe(settings);
    history.focus();
    expect(document.activeElement).toBe(history);
  });
});

describe("FunctionChips", () => {
  it("fills the chip in use, and lists only the plugins", () => {
    const onfunction = vi.fn();
    const root = render(FunctionChips, {
      chips: [
        { id: "jarvis.web", name: "Web" },
        { id: "jarvis.files", name: "Fichiers" },
      ],
      active: "jarvis.web",
      onfunction,
    });
    const buttons = [...root.querySelectorAll("button")];
    expect(buttons.map((b) => b.textContent?.trim())).toEqual(["Web", "Fichiers"]);
    expect(buttons.map((b) => b.getAttribute("aria-pressed"))).toEqual(["true", "false"]);
    buttons[1].click();
    expect(onfunction).toHaveBeenCalledWith("jarvis.files");
  });

  it("shows no chip and no navigation area with no plugin", () => {
    const root = render(FunctionChips, { chips: [], active: null, onfunction: () => {} });
    expect(root.querySelector("nav")).toBeNull();
    expect(root.querySelectorAll("button")).toHaveLength(0);
    expect(root.textContent).not.toContain("Réglages");
    expect(root.textContent).not.toContain("Historique");
  });
});

describe("Telemetry", () => {
  it("reads « — » for what the core does not know, in tabular figures", () => {
    const root = render(Telemetry, {
      tick: {
        vramUsedMib: null,
        vramTotalMib: null,
        gpuPercent: null,
        cpuPercent: null,
        tokensPerSecond: null,
        lastFirstWordMs: null,
        lastFirstTokenMs: null,
        contextUsedTokens: 0,
        contextMaxTokens: 32_768,
      },
      history: [],
      lang: "fr",
    });
    expect(find(root, "dl").classList).toContain("num");
    expect([...root.querySelectorAll("dd.figure")].map((d) => d.textContent?.replace(/ /g, " "))).toEqual([
      "—",
      "—",
      "—",
      "—",
      "—",
      "0 / 32 768",
    ]);
  });
});
