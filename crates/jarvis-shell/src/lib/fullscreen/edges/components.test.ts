// @vitest-environment happy-dom
// The header, the bar of functions and the telemetry as rendered: what a screen reader
// is told, and what each control calls.
import type { ComponentProps } from "svelte";
import { describe, expect, it, vi } from "vitest";
import { find, render } from "../../ui/test/mount";
import CornerActionsSource from "./CornerActions.svelte?raw";
import FunctionBar from "./FunctionBar.svelte";
import { texts } from "../../texts";
import Header from "./Header.svelte";
import HeaderSource from "./Header.svelte?raw";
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
    onreduce: () => {},
    ...props,
  });
}

describe("Header", () => {
  it("holds the corner actions in the top left corner and the clock with the model's state in the top right", () => {
    const root = header();
    // The brand is the hidden heading a screen reader lands on.
    expect(find(root, "h1").classList).toContain("visually-hidden");
    // The actions open the header on the left; the clock and the model's state close it on the right.
    const [start, end] = [...find(root, "header").children];
    expect(start.querySelectorAll("button")).toHaveLength(2);
    expect(start.querySelector("time")).toBeNull();
    expect(end.querySelector("time")).not.toBeNull();
    expect(end.querySelectorAll("button")).toHaveLength(0);
    expect(end.children[1]?.getAttribute("role")).toBe("status");
    // The live region is there, empty, so a later state is announced.
    expect(find(root, "[role=status]").textContent?.trim()).toBe("");
    expect(find(root, "time").getAttribute("datetime")).toBe("2026-12-01T09:42");
    expect(find(root, ".time").textContent).toBe("09:42");
    expect(find(root, ".date").textContent).toBe("Mardi 1 décembre");
  });

  it("shows the model starting, and a failure with what to do", () => {
    const starting = header({ model: { state: "starting" } });
    expect(find(starting, "[role=status]").textContent?.trim()).toBe("Le modèle démarre");
    // Under the date.
    expect(find(starting, ".clock + [role=status] .model")).toBeDefined();
    const down = header({ model: { state: "down", reason: "llama-server exited" } });
    expect(find(down, "[role=status] .model").classList).toContain("danger");
    expect(find(down, ".reason").textContent).toBe(texts.modelState.downHint);
  });

  it("writes the clock in the title's role, flush right, and opens the help past the bar of functions", () => {
    const styleOf = (source: string) => (source.match(/<style>([\s\S]*)<\/style>/)?.[1] ?? "").replace(/\/\*[\s\S]*?\*\//g, "");
    const headerStyle = styleOf(HeaderSource);
    const root = header();
    expect(find(root, ".time").classList).toContain("text-title");
    expect(find(root, ".end").classList).toContain("text-caption");
    expect(headerStyle).toMatch(/\.clock\s*\{[^}]*align-items:\s*flex-end/);
    expect(headerStyle).toMatch(/\.start\s*\{[^}]*margin-left:/);
    const cornerStyle = styleOf(CornerActionsSource);
    expect(cornerStyle).toMatch(/\.help\s*\{[^}]*left:\s*calc\(var\(--target-min\)/);
    expect(cornerStyle).not.toMatch(/\.help\s*\{[^}]*right:/);
  });

  it("keeps the right column within the width it is given", () => {
    expect(find<HTMLElement>(header({ infoWidth: 150 }), ".end").style.maxWidth).toBe("150px");
  });

  it("sets the right column in past a bar, and lets the pointer through its empty room", () => {
    expect(find<HTMLElement>(header({ infoInset: 45 }), ".end").style.marginRight).toBe("45px");
    const style = (HeaderSource.match(/<style>([\s\S]*)<\/style>/)?.[1] ?? "").replace(/\/\*[\s\S]*?\*\//g, "");
    expect(style).toMatch(/header\s*\{[^}]*pointer-events:\s*none/);
    expect(style).toMatch(/\.start,\s*\.end\s*\{[^}]*pointer-events:\s*auto/);
  });

  it("holds exactly the settings and history actions, no icon for the orb nor the view", () => {
    const root = header({ onminimal: () => {} });
    const buttons = [...root.querySelectorAll("button")];
    expect(buttons.map((b) => b.getAttribute("aria-label"))).toEqual(["Réglages", "Historique"]);
  });

  it("keeps only « Tout afficher » in the minimal view", () => {
    const onminimal = vi.fn();
    const root = header({ onminimal, minimal: true });
    const buttons = [...root.querySelectorAll("button")];
    expect(buttons.map((b) => b.getAttribute("aria-label"))).toEqual(["Vue épurée"]);
    expect(buttons[0].querySelector(".tooltip")?.textContent).toBe("Tout afficher");
    buttons[0].click();
    expect(onminimal).toHaveBeenCalledTimes(1);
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
    // In the top left corner, each opens toward the screen.
    expect([settings, history].every((b) => b.querySelector(".tooltip")?.classList.contains("below-start"))).toBe(true);
    settings.focus();
    expect(document.activeElement).toBe(settings);
    history.focus();
    expect(document.activeElement).toBe(history);
  });
});

describe("Header's lines under the clock", () => {
  const lines = [
    {
      source: "jarvis.weather",
      lead: null,
      text: { en: "4 °C, cloudy", fr: "4 °C, nuageux" },
      untilMs: AT + 60 * 60_000,
      open: "credit" as const,
    },
    {
      source: "jarvis.reminders",
      lead: { en: "10:29", fr: "10:29" },
      text: { en: "Call Alex", fr: "Appeler Alex" },
      untilMs: AT + 47 * 60_000,
      open: "window" as const,
    },
  ];
  const credits = { "jarvis.weather": "https://open-meteo.com/" };

  it("shows each line with its marker and text, a window as a button and a credit as a link", () => {
    const onopenline = vi.fn();
    const root = header({ lines, credits, onopenline });
    const shown = [...root.querySelectorAll(".home-lines .line")];
    expect(shown.map((line) => line.textContent?.replace(/\s+/g, " ").trim())).toEqual([
      "4 °C, nuageux",
      "10:29 Appeler Alex",
    ]);
    expect(shown[0].tagName).toBe("A");
    expect(shown[0].getAttribute("href")).toBe("https://open-meteo.com/");
    expect(shown[0].getAttribute("target")).toBe("_blank");
    // No marker, no element for one.
    expect(shown[0].querySelector("b")).toBeNull();
    expect(shown[1].tagName).toBe("BUTTON");
    (shown[1] as HTMLButtonElement).click();
    expect(onopenline).toHaveBeenCalledWith("jarvis.reminders", shown[1]);
  });

  it("shows nothing for a line past its end, a hidden source or the minimal view", () => {
    const now = { now: () => AT };
    expect(
      header({ wallClock: now, lines: [{ ...lines[0], untilMs: AT - 1 }] }).querySelector(".home-lines"),
    ).toBeNull();
    expect(header({ lines, hidden: ["jarvis.reminders"] }).querySelectorAll(".line")).toHaveLength(1);
    expect(header({ lines, minimal: true }).querySelector(".home-lines")).toBeNull();
  });
});

describe("FunctionBar", () => {
  const entries = [
    { id: "jarvis.reminders", name: "Rappels", icon: "<svg/>" },
    { id: "jarvis.files", name: "Fichiers", icon: null },
  ];

  it("names each icon by its function, marks the open windows and opens one from its button", () => {
    const ontoggle = vi.fn();
    const root = render(FunctionBar, { side: "left", entries, active: null, open: ["jarvis.files"], ontoggle });
    const nav = find(root, "nav");
    expect(nav.getAttribute("aria-label")).toBe(texts.functions.label);
    expect(nav.classList.contains("left")).toBe(true);
    const buttons = [...root.querySelectorAll("button")];
    expect(buttons.map((b) => b.getAttribute("aria-label"))).toEqual(["Rappels", "Fichiers"]);
    expect(buttons.map((b) => b.getAttribute("aria-pressed"))).toEqual(["false", "true"]);
    // The plugin's own drawing as an image; the neutral icon without one.
    expect(buttons[0].querySelector("img")).not.toBeNull();
    expect(buttons[1].querySelector("svg path")).not.toBeNull();
    buttons[0].click();
    expect(ontoggle).toHaveBeenCalledWith("jarvis.reminders", buttons[0]);
  });

  it("sits on the side the settings say, and marks the function in use", () => {
    const root = render(FunctionBar, { side: "top", entries, active: "jarvis.reminders", open: [], ontoggle: () => {} });
    expect(find(root, "nav").classList.contains("top")).toBe(true);
    expect(root.querySelectorAll(".mark")).toHaveLength(1);
  });

  it("shows no bar with no function on", () => {
    const root = render(FunctionBar, { side: "right", entries: [], active: null, open: [], ontoggle: () => {} });
    expect(root.querySelector("nav")).toBeNull();
  });
});

describe("Telemetry", () => {
  it("reads « — » for what the core does not know, in tabular figures", () => {
    const root = render(Telemetry, {
      tick: {
        vramUsedMib: null,
        vramTotalMib: null,
        gpuPercent: null,
        gpuName: null,
        cpuPercent: null,
        online: true,
        tokensPerSecond: null,
        lastFirstWordMs: null,
        lastFirstTokenMs: null,
        contextUsedTokens: 0,
        contextMaxTokens: 32_768,
      },
      history: [],
      processor: null,
      lang: "fr",
    });
    expect(find(root, "dl").classList).toContain("num");
    expect([...root.querySelectorAll("dd.figure")].map((d) => d.textContent)).toEqual(["—", "—", "—"]);
    // The footer's three figures: CPU, GPU and speed.
    expect([...root.querySelectorAll("dt")].map((d) => d.textContent)).toEqual(["CPU", "GPU", "Débit"]);
    // No name to show: the keyboard does not stop there.
    expect(root.querySelector(".tooltip")).toBeNull();
    expect(root.querySelector("[tabindex]")).toBeNull();
  });

  it("names the processor and the card measured over their loads, reached by the keyboard too", () => {
    const root = render(Telemetry, {
      tick: {
        vramUsedMib: 4_349,
        vramTotalMib: 16_368,
        gpuPercent: 93,
        gpuName: "AMD Radeon RX 6800 XT",
        cpuPercent: 12,
        online: true,
        tokensPerSecond: 88,
        lastFirstWordMs: null,
        lastFirstTokenMs: null,
        contextUsedTokens: 0,
        contextMaxTokens: 32_768,
      },
      history: [],
      processor: "AMD Ryzen 7 7800X3D",
      lang: "fr",
    });
    expect([...root.querySelectorAll(".tooltip")].map((d) => d.textContent)).toEqual(["AMD Ryzen 7 7800X3D", "AMD Radeon RX 6800 XT"]);
    expect(find(root, ".cpu .tooltip").textContent).toBe("AMD Ryzen 7 7800X3D");
    expect([...root.querySelectorAll("[tabindex]")].map((d) => d.className.split(" ")[0])).toEqual(["cpu", "gpu"]);
  });
});

describe("Header's help", () => {
  const hints = [
    { keys: ["Ctrl", "Maj", "Espace"], action: "M'appeler" },
    { keys: ["A…Z"], action: "Écrire une demande" },
    { keys: ["Échap"], action: "Réduire en orbe", move: "reduce" as const },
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

  it("titles the panel « Raccourcis » and draws each hint as keys beside its action", async () => {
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

  it("does from a line what its key does, and closes", async () => {
    const onreduce = vi.fn();
    const onminimal = vi.fn();
    const root = header({
      hints: [...hints, { keys: ["Ctrl", "E"], action: "Vue épurée", move: "minimal" as const }],
      onreduce,
      onminimal,
    });
    const help = find<HTMLButtonElement>(root, 'button[aria-label="Aide"]');
    const panel = find<HTMLElement>(root, `#${help.getAttribute("aria-controls")}`);
    const lines = [...panel.querySelectorAll<HTMLButtonElement>("dd button")];
    expect(lines.map((b) => b.textContent)).toEqual(["Réduire en orbe", "Vue épurée"]);
    for (const line of lines) {
      help.click();
      await Promise.resolve();
      line.click();
      await Promise.resolve();
      expect(panel.hidden).toBe(true);
    }
    expect(onreduce).toHaveBeenCalledTimes(1);
    expect(onminimal).toHaveBeenCalledTimes(1);
  });

  it("keeps the focus where it is on a press inside, and gives it back to its button after a line", async () => {
    const root = header({ hints });
    const help = find<HTMLButtonElement>(root, 'button[aria-label="Aide"]');
    help.click();
    await Promise.resolve();
    const press = new MouseEvent("mousedown", { bubbles: true, cancelable: true });
    find(root, "dl").dispatchEvent(press);
    expect(press.defaultPrevented).toBe(true);
    const line = [...root.querySelectorAll<HTMLButtonElement>("dd button")].at(-1);
    line?.focus();
    line?.click();
    await Promise.resolve();
    expect(document.activeElement).toBe(help);
  });

  it("closes on a press outside, not inside", async () => {
    const root = header({ hints });
    const help = find<HTMLButtonElement>(root, 'button[aria-label="Aide"]');
    help.click();
    await Promise.resolve();
    find(root, "dl").dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }));
    await Promise.resolve();
    expect(help.getAttribute("aria-expanded")).toBe("true");
    document.body.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }));
    await Promise.resolve();
    expect(help.getAttribute("aria-expanded")).toBe("false");
  });

  it("closes on Escape with the focus outside the corner", async () => {
    const root = header({ hints });
    const help = find<HTMLButtonElement>(root, 'button[aria-label="Aide"]');
    help.click();
    await Promise.resolve();
    const escape = new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
    document.body.dispatchEvent(escape);
    await Promise.resolve();
    expect(escape.defaultPrevented).toBe(true);
    expect(help.getAttribute("aria-expanded")).toBe("false");
  });

  it("shows no help button without keys to list", () => {
    expect(header().querySelector('button[aria-label="Aide"]')).toBeNull();
  });
});
