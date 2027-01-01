// @vitest-environment happy-dom
// « Affichage » against a fake core that keeps the settings it accepts.
import { setLanguage } from "../language.svelte";
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { ConnectionInfo } from "../protocol/ConnectionInfo";
import type { CoreSettings } from "../protocol/CoreSettings";
import type { DisplaySettings } from "../protocol/DisplaySettings";
import type { PluginInfo } from "../protocol/PluginInfo";
import type { PluginState } from "../protocol/PluginState";
import answered from "../protocol/fixtures/outcomes/display.screens.json";
import { initialState } from "../stores/hud";
import { settings } from "../stores/test/settings";
import { texts } from "../texts";
import { find, render } from "../ui/test/mount";
import DisplaySection from "./DisplaySection.svelte";

const SCREENS = answered as Extract<CommandOutcome, { status: "screens" }>;
const [FIRST, SECOND] = SCREENS.screens.map((screen) => screen.id);
const { telemetry: TELEMETRY, mode: MODE, screen: SCREEN, resolution: RESOLUTION, windowSize: SIZE, homeLines: LINES, minimalView: MINIMAL, refused } = texts.display;

/** The answer of the shell while the settings choose `screen`: it says which one Jarvis takes. */
function screensFor(screen: string | null): typeof SCREENS {
  const current = SCREENS.screens.find((one) => one.id === screen)?.id ?? FIRST;
  return { ...SCREENS, screens: SCREENS.screens.map((one) => ({ ...one, current: one.id === current })) };
}

interface Core {
  root: HTMLElement;
  /** The settings the core holds; `settings.update` changes them. */
  held: CoreSettings;
  sent: Command[];
}

/** The section on a core holding `display`; `answers` replace what it answers. */
async function open(
  display: Partial<DisplaySettings> = {},
  answers: Partial<Record<Command["type"], (command: Command) => Promise<CommandOutcome>>> = {},
): Promise<Core> {
  const base = settings({ revision: 7 });
  const core: Core = {
    root: document.body,
    held: { ...base, display: { ...base.display, ...display } },
    sent: [],
  };
  const send = vi.fn<Send>(async (command) => {
    core.sent.push(command);
    const answer = answers[command.type];
    if (answer !== undefined) return answer(command);
    if (command.type === "settings.get") return { status: "settings", settings: core.held };
    if (command.type === "display.screens") return screensFor(core.held.display.screen);
    if (command.type === "plugin.list") return { status: "plugins", plugins: [] };
    if (command.type === "connection.list") return { status: "connections", connections: [] };
    if (command.type === "settings.update") {
      const { revision } = core.held;
      if (command.settings.revision !== revision) {
        return { status: "rejected", error: { code: "conflict", current: revision } };
      }
      core.held = { ...command.settings, revision: revision + 1 };
      return { status: "accepted" };
    }
    throw new Error(`unexpected ${command.type}`);
  });
  core.root = render(DisplaySection, { hud: initialState(), send });
  await settle();
  return core;
}

async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

const titles = (root: HTMLElement) => [...root.querySelectorAll("label")].map((label) => label.textContent);

function list(root: HTMLElement, title: string): HTMLSelectElement {
  const label = [...root.querySelectorAll("label")].find((one) => one.textContent === title);
  if (label === undefined) throw new Error(`no row ${title}`);
  return find<HTMLSelectElement>(root, `#${CSS.escape(label.htmlFor)}`);
}

const labels = (select: HTMLSelectElement) =>
  [...select.options].map((option) => option.textContent?.replaceAll("\u00a0", " "));

async function pick(root: HTMLElement, title: string, value: string): Promise<void> {
  const select = list(root, title);
  select.value = value;
  select.dispatchEvent(new Event("change", { bubbles: true }));
  await settle();
}

describe("« Affichage »", () => {
  it("changes the mode, the other settings kept, and says what each one does", async () => {
    const core = await open();
    const before = core.held;
    expect(labels(list(core.root, MODE.title))).toEqual(["Plein écran", "Plein écran fenêtré", "Fenêtré"]);
    expect(core.root.textContent).toContain(MODE.help.fullscreen);

    await pick(core.root, MODE.title, "borderless");

    expect(core.sent).toContainEqual({
      type: "settings.update",
      settings: { ...before, display: { ...before.display, mode: "borderless" } },
    });
    expect(list(core.root, MODE.title).value).toBe("borderless");
    expect(core.root.textContent).toContain(MODE.help.borderless);
  });

  it("sends a second change at the revision the first one made", async () => {
    const core = await open();
    await pick(core.root, MODE.title, "windowed");
    await pick(core.root, SIZE.title, "1600x900");
    expect(core.held.display).toEqual({
      mode: "windowed",
      screen: null,
      resolution: null,
      windowSize: { width: 1600, height: 900 },
      hiddenHomeLines: [],
      minimalView: false,
    });
    expect(core.held.revision).toBe(9);
    expect(core.root.textContent).not.toContain(refused.conflict);
  });

  it("offers a resolution when the screen is filled, a window size in a window", async () => {
    for (const mode of ["fullscreen", "borderless"] as const) {
      expect(titles((await open({ mode })).root)).toEqual([MODE.title, SCREEN.title, RESOLUTION.title, TELEMETRY.title, MINIMAL.title]);
    }
    expect(titles((await open({ mode: "windowed" })).root)).toEqual([MODE.title, SCREEN.title, SIZE.title, TELEMETRY.title, MINIMAL.title]);
  });

  it("turns the minimal view on with its switch", async () => {
    const core = await open();
    const input = list(core.root, MINIMAL.title) as unknown as HTMLInputElement;
    expect(input.checked).toBe(false);
    input.click();
    await settle();
    expect(core.held.display.minimalView).toBe(true);
    expect(input.checked).toBe(true);
  });

  /** The sides of « Icônes des fonctions ». */
  const sides = (root: HTMLElement) => [...root.querySelectorAll<HTMLButtonElement>("[role=group] button")];
  const heldSide = (root: HTMLElement) =>
    root.querySelector("[role=group] button[aria-pressed=true]")?.textContent?.trim();

  it("shows or hides the measurements, the display kept", async () => {
    const core = await open();
    const before = core.held;
    const input = list(core.root, TELEMETRY.title) as unknown as HTMLInputElement;
    expect(input.checked).toBe(before.showTelemetry);
    input.click();
    await settle();
    expect(core.sent).toContainEqual({
      type: "settings.update",
      settings: { ...before, showTelemetry: !before.showTelemetry },
    });
    expect(input.checked).toBe(!before.showTelemetry);
  });

  it("moves the function icons, the next change sent at the revision it made", async () => {
    const core = await open();
    const before = core.held;
    expect(sides(core.root).map((side) => side.textContent?.trim())).toEqual(["Gauche", "Haut", "Droite"]);
    expect(heldSide(core.root)).toBe("Gauche");

    sides(core.root)[2].click();
    await settle();
    expect(core.sent).toContainEqual({ type: "settings.update", settings: { ...before, functionBar: "right" } });
    expect(heldSide(core.root)).toBe("Droite");

    await pick(core.root, MODE.title, "windowed");
    expect(core.held).toMatchObject({ functionBar: "right", revision: 9 });
    expect(core.root.textContent).not.toContain(refused.conflict);
  });

  it("leaves the icons where the core keeps them when the change is refused, and says why", async () => {
    const { root } = await open(
      {},
      { "settings.update": async () => ({ status: "rejected", error: { code: "invalid_argument", reason: "x" } }) },
    );
    sides(root)[1].click();
    await settle();
    expect(heldSide(root)).toBe("Gauche");
    expect(root.textContent).toContain(refused.other);
  });

  function linePlugin(
    id: string,
    name: string,
    line: boolean,
    state: PluginState = { status: "running" },
  ): PluginInfo {
    return {
      manifest: {
        plugin: {
          id,
          name: { en: name, fr: name },
          description: { en: "D" },
          version: "0.1.0",
          api: "1",
          defaultEnabled: true,
          permissions: line ? ["notify"] : [],
          hosts: [],
          requires: [],
          icon: "icon.svg",
        },
        engine: null,
        front: null,
        ...(line ? { home: { line: true } } : {}),
        settings: [],
      },
      state,
    };
  }

  const AGENDA: ConnectionInfo = {
    connection: {
      kind: "local",
      id: "agenda-1",
      name: "Google Agenda",
      command: "agenda",
      args: [],
      env: [],
    },
    state: { status: "disconnected" },
    home: "mcp:agenda-1",
  };

  it("lists a switch per source that declares a line and hides one source at a time", async () => {
    const weather = linePlugin("jarvis.weather", "Météo", true);
    const reminders = linePlugin("jarvis.reminders", "Rappels", true);
    const withoutLine = linePlugin("jarvis.notes", "Notes", false);
    const google = linePlugin("jarvis.google", "Google", false);
    google.manifest.home = {
      line: false,
      read: { tool: "list_events", arguments: { orderBy: "startTime" } },
    };
    const core = await open(
      {},
      {
        "plugin.list": async () => ({
          status: "plugins",
          plugins: [weather, reminders, withoutLine, google],
        }),
        "connection.list": async () => ({ status: "connections", connections: [AGENDA] }),
      },
    );
    expect(titles(core.root)).toEqual([
      MODE.title,
      SCREEN.title,
      RESOLUTION.title,
      TELEMETRY.title,
      MINIMAL.title,
      "Météo",
      "Rappels",
      "Google",
      "Google Agenda",
    ]);
    expect(core.root.textContent).toContain(LINES.title);
    expect(core.root.textContent).toContain(LINES.help);

    const input = list(core.root, "Météo") as unknown as HTMLInputElement;
    expect(input.checked).toBe(true);
    input.click();
    await settle();
    expect(core.held.display.hiddenHomeLines).toEqual(["jarvis.weather"]);
    expect(input.checked).toBe(false);

    input.click();
    await settle();
    expect(core.held.display.hiddenHomeLines).toEqual([]);
    expect(input.checked).toBe(true);
  });

  it("keeps a hidden source hidden and says when its function is disabled", async () => {
    const weather = linePlugin("jarvis.weather", "Météo", true, { status: "disabled" });
    const core = await open(
      { hiddenHomeLines: ["jarvis.weather"] },
      { "plugin.list": async () => ({ status: "plugins", plugins: [weather] }) },
    );
    expect(core.root.textContent).toContain(LINES.disabled);
    const input = list(core.root, "Météo") as unknown as HTMLInputElement;
    expect(input.checked).toBe(false);
  });

  it("lists the resolutions of the screen in use, its own first", async () => {
    const core = await open();
    expect(labels(list(core.root, RESOLUTION.title))).toEqual([
      "Celle de l'écran · 1920 × 1080",
      "1600 × 900",
      "1366 × 768",
      "1280 × 720",
    ]);
    await pick(core.root, RESOLUTION.title, "1280x720");
    expect(core.held.display.resolution).toEqual({ width: 1280, height: 720 });
    await pick(core.root, RESOLUTION.title, "");
    expect(core.held.display.resolution).toBeNull();
  });

  it("moves to another screen, its sizes read again and the choices kept", async () => {
    const small = { width: 1280, height: 720 };
    const core = await open({ resolution: small, windowSize: small });
    expect(labels(list(core.root, SCREEN.title))).toEqual(["Écran principal · 1920 × 1080", "Écran 2 · 2560 × 1440"]);

    await pick(core.root, SCREEN.title, SECOND);

    expect(core.held.display).toEqual({
      mode: "fullscreen",
      screen: SECOND,
      resolution: small,
      windowSize: small,
      hiddenHomeLines: [],
      minimalView: false,
    });
    expect(labels(list(core.root, RESOLUTION.title))[0]).toBe("Celle de l'écran · 2560 × 1440");

    await pick(core.root, SCREEN.title, "");
    expect(core.held.display.screen).toBeNull();
  });

  it("shows the primary screen once, chosen by its name or followed", async () => {
    const { root } = await open({ screen: FIRST });
    expect(list(root, SCREEN.title).value).toBe("");
    expect(list(root, SCREEN.title).options).toHaveLength(2);
  });

  it("keeps an unplugged screen as the choice, and says where Jarvis is meanwhile", async () => {
    const { root } = await open({ screen: "gone" });
    const screens = list(root, SCREEN.title);
    expect(screens.value).toBe("gone");
    expect(screens.selectedOptions[0].textContent).toBe(SCREEN.missing);
    expect(root.textContent).toContain(SCREEN.missingHelp);
    // The sizes are those of the screen that stands in for it.
    expect(labels(list(root, RESOLUTION.title))[0]).toBe("Celle de l'écran · 1920 × 1080");
  });

  it("shows a size this screen does not offer rather than another one", async () => {
    const { root } = await open({ resolution: { width: 800, height: 450 } });
    expect(list(root, RESOLUTION.title).value).toBe("800x450");
  });

  it("offers no screen where the system places the windows", async () => {
    const { root } = await open({}, { "display.screens": async () => ({ ...SCREENS, placeable: false }) });
    expect(titles(root)).toEqual([MODE.title, RESOLUTION.title, TELEMETRY.title, MINIMAL.title]);
  });

  it("still sets the mode when the screens cannot be read, and says so", async () => {
    const core = await open(
      {},
      {
        "display.screens": async () => ({
          status: "rejected",
          error: { code: "unavailable", command: "display.screens" },
        }),
      },
    );
    expect(titles(core.root)).toEqual([MODE.title, TELEMETRY.title, MINIMAL.title]);
    expect(core.root.textContent).toContain(texts.display.screensUnknown);
    await pick(core.root, MODE.title, "windowed");
    expect(core.held.display.mode).toBe("windowed");
  });

  it("reads the screens again when the window gets the focus back", async () => {
    let plugged = SCREENS.screens.slice(0, 1);
    const { root } = await open({}, { "display.screens": async () => ({ ...SCREENS, screens: plugged }) });
    expect(list(root, SCREEN.title).options).toHaveLength(1);
    expect(root.textContent).toContain(SCREEN.alone);
    plugged = SCREENS.screens;
    window.dispatchEvent(new Event("focus"));
    await settle();
    expect(list(root, SCREEN.title).options).toHaveLength(2);
  });

  it("goes back to what the core holds when a change is refused, and says why on its row", async () => {
    for (const [answer, why] of [
      [async () => ({ status: "rejected", error: { code: "conflict", current: 9 } }), refused.conflict],
      [async () => ({ status: "rejected", error: { code: "invalid_argument", reason: "x" } }), refused.other],
      [async () => Promise.reject(new Error("no core")), refused.unreachable],
    ] as [() => Promise<CommandOutcome>, string][]) {
      const { root } = await open({}, { "settings.update": answer });
      await pick(root, RESOLUTION.title, "1600x900");
      const resolution = list(root, RESOLUTION.title);
      expect(resolution.value).toBe("");
      expect(resolution.getAttribute("aria-invalid")).toBe("true");
      expect(find(root, `#${CSS.escape(resolution.getAttribute("aria-describedby") ?? "")}`).textContent).toBe(why);
      expect(list(root, MODE.title).getAttribute("aria-invalid")).toBeNull();
    }
  });

  it("takes one change at a time: a choice made meanwhile goes back", async () => {
    let answer: (outcome: CommandOutcome) => void = () => {};
    const core = await open({}, { "settings.update": () => new Promise((resolve) => (answer = resolve)) });
    await pick(core.root, MODE.title, "windowed");
    expect(list(core.root, MODE.title).getAttribute("aria-disabled")).toBe("true");
    await pick(core.root, MODE.title, "borderless");
    expect(core.sent.filter((command) => command.type === "settings.update")).toHaveLength(1);
    expect(list(core.root, MODE.title).value).toBe("fullscreen");
    answer({ status: "accepted" });
    await settle();
    expect(list(core.root, MODE.title).value).toBe("windowed");
  });

  it("waits for the settings before anything can be chosen", async () => {
    const { root } = await open({}, { "settings.get": () => Promise.reject(new Error("no core")) });
    expect(titles(root)).toEqual([MODE.title]);
    expect(list(root, MODE.title).disabled).toBe(true);
    expect(root.textContent).toContain(texts.display.unknown);
  });
});

describe("the language of the icons' sides", () => {
  it("follows a change while the section is open", async () => {
    const { root } = await open();
    const buttons = () => [...root.querySelectorAll("button")].map((button) => button.textContent?.trim());
    expect(buttons()).toContain("Gauche");
    setLanguage("en");
    flushSync();
    expect(buttons()).toContain("Left");
    setLanguage("fr");
  });
});

describe("the language of the lists", () => {
  it("follows a change while the section is open", async () => {
    const { root } = await open();
    setLanguage("en");
    flushSync();
    expect([...root.querySelectorAll("option")].map((option) => option.textContent)).toContain("Windowed");
    setLanguage("fr");
  });
});
