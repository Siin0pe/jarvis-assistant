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
  return render(Header, { lang: "fr", model: null, reachingOut: [], wallClock: clock, onreduce: () => {}, ...props });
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

  it("reduces on « Réduire »", () => {
    const onreduce = vi.fn();
    const root = header({ onreduce });
    find(root, "button").click();
    expect(onreduce).toHaveBeenCalledTimes(1);
  });
});

describe("FunctionChips", () => {
  it("fills the chip in use, and keeps « Réglages » and « Historique » after the plugins", () => {
    const onfunction = vi.fn();
    const root = render(FunctionChips, {
      chips: [
        { id: "jarvis.web", name: "Web" },
        { id: "jarvis.files", name: "Fichiers" },
      ],
      active: "jarvis.web",
      onfunction,
      onsettings: () => {},
      onhistory: () => {},
    });
    const buttons = [...root.querySelectorAll("button")];
    expect(buttons.map((b) => b.textContent?.trim())).toEqual(["Web", "Fichiers", "Réglages", "Historique"]);
    expect(buttons.map((b) => b.getAttribute("aria-pressed"))).toEqual(["true", "false", "false", "false"]);
    buttons[1].click();
    expect(onfunction).toHaveBeenCalledWith("jarvis.files");
  });

  it("shows « Réglages » alone with no plugin", () => {
    const onsettings = vi.fn();
    const root = render(FunctionChips, {
      chips: [],
      active: null,
      onfunction: () => {},
      onsettings,
      onhistory: () => {},
    });
    expect(find(root, "nav").getAttribute("aria-label")).toBe("Fonctions");
    find(root, "button").click();
    expect(onsettings).toHaveBeenCalledTimes(1);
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
