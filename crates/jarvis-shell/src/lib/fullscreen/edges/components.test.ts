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
    wallClock: clock,
    onsettings: () => {},
    onhistory: () => {},
    ...props,
  });
}

describe("Header", () => {
  it("shows no brand nor tagline, only the corner actions and the clock (JAR-221)", () => {
    const root = header();
    expect(root.querySelector(".tagline")).toBeNull();
    expect(root.textContent).not.toContain("Modèle local");
    // The brand is the hidden heading a screen reader lands on.
    expect(find(root, "h1").classList).toContain("visually-hidden");
    // The actions open the header, the clock closes it: apart, in two corners.
    const [start, end] = [...find(root, "header").children];
    expect(start.querySelectorAll("button")).toHaveLength(2);
    // The corner holds the actions alone; the model's state sits under the
    // clock (JAR-239).
    expect(start.querySelector("[role=status]")).toBeNull();
    expect(end.firstElementChild?.tagName).toBe("TIME");
    expect(end.children[1]?.getAttribute("role")).toBe("status");
    // The live region is there, empty, so a later state is announced.
    expect(find(root, "[role=status]").textContent?.trim()).toBe("");
    expect(find(root, "time").getAttribute("datetime")).toBe("2026-12-01T09:42");
    expect(find(root, ".time").textContent).toBe("09:42");
    expect(find(root, ".date").textContent).toBe("Mardi 1 décembre");
  });

  it("shows the model starting, and a failure with its reason", () => {
    const starting = header({ model: { state: "starting" } });
    expect(find(starting, "[role=status]").textContent?.trim()).toBe("Le modèle démarre");
    // Under the clock, never beside the corner actions (JAR-239).
    expect(find(starting, "time + [role=status] .model")).toBeDefined();
    expect(find(starting, "header").firstElementChild?.querySelector(".model")).toBeNull();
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
    expect([...root.querySelectorAll("dd.figure")].map((d) => d.textContent)).toEqual(["—", "—", "—"]);
    // CPU, GPU and speed only: no graphics memory, first token nor context (JAR-221).
    expect([...root.querySelectorAll("dt")].map((d) => d.textContent)).toEqual(["CPU", "GPU", "Débit"]);
  });
});

describe("Header's help (JAR-221)", () => {
  const hints = [
    { keys: ["Ctrl", "Maj", "Espace"], action: "M'appeler" },
    { keys: ["A…Z"], action: "Écrire une demande" },
    { keys: ["Échap"], action: "Passer en mode orbe" },
  ];

  it("keeps the keys behind a corner button, hidden until asked", () => {
    const root = header({ hints });
    const help = find<HTMLButtonElement>(root, 'button[aria-label="Aide"]');
    const panel = find<HTMLElement>(root, `#${help.getAttribute("aria-controls")}`);
    expect(help.getAttribute("aria-expanded")).toBe("false");
    expect(panel.hidden).toBe(true);
    help.click();
    return Promise.resolve().then(() => {
      expect(help.getAttribute("aria-expanded")).toBe("true");
      expect(panel.hidden).toBe(false);
    });
  });

  it("titles the panel « Raccourcis » and draws each hint as keys beside its action (JAR-228)", async () => {
    const root = header({ hints });
    const help = find<HTMLButtonElement>(root, 'button[aria-label="Aide"]');
    help.click();
    await Promise.resolve();
    const panel = find<HTMLElement>(root, `#${help.getAttribute("aria-controls")}`);
    const title = find<HTMLElement>(panel, `#${panel.getAttribute("aria-labelledby")}`);
    expect(panel.getAttribute("role")).toBe("group");
    expect(title.textContent).toBe("Raccourcis");
    const terms = [...panel.querySelectorAll("dt")];
    expect(terms.map((dt) => [...dt.querySelectorAll("kbd")].map((k) => k.textContent))).toEqual(
      hints.map((h) => h.keys),
    );
    // A screen reader hears the keys once, joined, not each drawn key and its « + ».
    expect(terms.map((dt) => dt.querySelector(".visually-hidden")?.textContent)).toEqual([
      "Ctrl + Maj + Espace",
      "A…Z",
      "Échap",
    ]);
    expect(terms.every((dt) => dt.querySelector(".keys")?.getAttribute("aria-hidden") === "true")).toBe(true);
    expect([...panel.querySelectorAll("dd")].map((dd) => dd.textContent)).toEqual(hints.map((h) => h.action));
  });

  it("closes on a second click", async () => {
    const root = header({ hints });
    const help = find<HTMLButtonElement>(root, 'button[aria-label="Aide"]');
    help.click();
    await Promise.resolve();
    help.click();
    await Promise.resolve();
    expect(help.getAttribute("aria-expanded")).toBe("false");
    expect(find<HTMLElement>(root, `#${help.getAttribute("aria-controls")}`).hidden).toBe(true);
  });

  it("closes when the focus leaves the corner, not when it moves inside it", async () => {
    const root = header({ hints });
    const help = find<HTMLButtonElement>(root, 'button[aria-label="Aide"]');
    const settings = find<HTMLButtonElement>(root, 'button[aria-label="Réglages"]');
    help.click();
    await Promise.resolve();
    help.dispatchEvent(new FocusEvent("focusout", { bubbles: true, relatedTarget: settings }));
    await Promise.resolve();
    expect(help.getAttribute("aria-expanded")).toBe("true");
    help.dispatchEvent(new FocusEvent("focusout", { bubbles: true, relatedTarget: document.body }));
    await Promise.resolve();
    expect(help.getAttribute("aria-expanded")).toBe("false");
  });

  it("closes on Escape before the window reduces", async () => {
    const root = header({ hints });
    const help = find<HTMLButtonElement>(root, 'button[aria-label="Aide"]');
    help.click();
    await Promise.resolve();
    const escape = new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
    help.dispatchEvent(escape);
    await Promise.resolve();
    expect(escape.defaultPrevented).toBe(true);
    expect(help.getAttribute("aria-expanded")).toBe("false");
  });

  it("lets Escape through to the window while the help is closed", () => {
    const root = header({ hints });
    const help = find<HTMLButtonElement>(root, 'button[aria-label="Aide"]');
    const escape = new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
    help.dispatchEvent(escape);
    expect(escape.defaultPrevented).toBe(false);
  });

  it("shows no help button without keys to list", () => {
    expect(header().querySelector('button[aria-label="Aide"]')).toBeNull();
  });
});
