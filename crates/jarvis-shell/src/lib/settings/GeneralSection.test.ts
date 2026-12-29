// @vitest-environment happy-dom
// « Général » against a fake core: the light theme, the place of the bar of
// functions and « Relancer l'accueil ».
import { setLanguage } from "../language.svelte";
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import { LANGUAGES } from "../i18n";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { CoreStatus } from "../protocol/CoreStatus";
import { initialState } from "../stores/hud";
import { settings } from "../stores/test/settings";
import { texts } from "../texts";
import { find, render } from "../ui/test/mount";
import GeneralSection from "./GeneralSection.svelte";
import { ThemeChoice } from "./theme.svelte";

const STATUS = {
  status: "status",
  core: { theme: { pluginId: null, appearance: "dark" } } as CoreStatus,
} satisfies CommandOutcome;

type Answers = Partial<Record<Command["type"], CommandOutcome | Error>>;

/** A core that answers each command type from `answers`, `unavailable` otherwise. */
function core(answers: Answers): { send: Send; sent: Command[] } {
  const sent: Command[] = [];
  const send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    const answer = answers[command.type];
    if (answer instanceof Error) throw answer;
    return answer ?? { status: "rejected", error: { code: "unavailable", command: command.type } };
  });
  return { send, sent };
}

/** Lets the fake core answer, then draws. */
async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

function mount(answers: Answers): { root: HTMLElement; sent: Command[]; theme: ThemeChoice } {
  const { send, sent } = core({ status: STATUS, ...answers });
  const theme = new ThemeChoice(send);
  void theme.load();
  const root = render(GeneralSection, { hud: initialState(), send, theme });
  return { root, sent, theme };
}

/** The switches by their label. */
function switches(root: HTMLElement): Record<string, boolean> {
  return Object.fromEntries(
    [...root.querySelectorAll<HTMLInputElement>("input[role=switch]")].map((input) => [
      root.querySelector(`label[for="${input.id}"]`)?.textContent ?? "",
      input.checked,
    ]),
  );
}

function click(root: HTMLElement, label: string): void {
  const input = [...root.querySelectorAll<HTMLInputElement>("input[role=switch]")].find(
    (i) => root.querySelector(`label[for="${i.id}"]`)?.textContent === label,
  );
  if (input === undefined) throw new Error(`no switch ${label}`);
  input.click();
  flushSync();
}

describe("GeneralSection", () => {
  it("asks the core for the light theme and keeps the plugin colors in use", async () => {
    const { root, sent, theme } = mount({ "theme.select": { status: "accepted" } });
    await settle();
    theme.follow({ pluginId: "jarvis.neon", appearance: "dark" });
    flushSync();
    click(root, "Thème clair");
    await settle();
    expect(sent.at(-1)).toEqual({ type: "theme.select", theme: { pluginId: "jarvis.neon", appearance: "light" } });
    expect(theme.appearance).toBe("light");
    expect(switches(root)["Thème clair"]).toBe(true);
  });

  it("marks the theme switch pending with aria-disabled, and sends once while a change is on its way", async () => {
    let answer: (outcome: CommandOutcome) => void = () => {};
    const sent: Command[] = [];
    const send = vi.fn((command: Command): Promise<CommandOutcome> => {
      sent.push(command);
      if (command.type === "status") return Promise.resolve(STATUS);
      if (command.type === "theme.select") return new Promise((resolve) => (answer = resolve));
      return Promise.resolve({ status: "rejected", error: { code: "unavailable", command: command.type } });
    });
    const theme = new ThemeChoice(send);
    void theme.load();
    const root = render(GeneralSection, { hud: initialState(), send, theme });
    await settle();
    const input = [...root.querySelectorAll<HTMLInputElement>("input[role=switch]")].find(
      (one) => root.querySelector(`label[for="${one.id}"]`)?.textContent === "Thème clair",
    );
    if (input === undefined) throw new Error("no theme switch");
    input.click();
    flushSync();
    expect(input.getAttribute("aria-disabled")).toBe("true");
    expect(input.hasAttribute("disabled")).toBe(false);
    input.click();
    flushSync();
    expect(sent.filter((command) => command.type === "theme.select")).toHaveLength(1);
    answer({ status: "accepted" });
    await settle();
  });

  it("keeps the theme when the core refuses it", async () => {
    const { root, theme } = mount({
      "theme.select": { status: "rejected", error: { code: "invalid_argument", reason: "x" } },
    });
    await settle();
    click(root, "Thème clair");
    await settle();
    expect(theme.appearance).toBe("dark");
    expect(switches(root)["Thème clair"]).toBe(false);
    expect(root.textContent).toContain("Le thème n'a pas changé. Réessaie dans un instant.");
  });

  /** « Relancer l'accueil », the row's own button. */
  function restartButton(root: HTMLElement): HTMLButtonElement {
    const found = [...root.querySelectorAll("button")].find(
      (one) => one.textContent?.trim() === texts.general.restart.action,
    );
    if (found === undefined) throw new Error("nothing says Relancer l'accueil");
    return found;
  }

  it("offers « Relancer l'accueil », which asks the core to reopen the journey", async () => {
    const { root, sent } = mount({
      "onboarding.restart": {
        status: "onboarding",
        onboarding: {
          steps: ["folder", "welcome", "machine", "model", "voice", "microphone", "download", "ready"],
          step: "welcome",
          open: true,
          relaunched: true,
          machine: null,
          models: [],
          profileChosen: false,
          modelsFolder: null,
        },
      },
    });
    await settle();

    restartButton(root).click();
    await settle();

    expect(sent.at(-1)).toEqual({ type: "onboarding.restart" });
  });

  it("says why the welcome could not be reopened", async () => {
    const { root } = mount({
      "onboarding.restart": { status: "rejected", error: { code: "onboarding_refused", step: "welcome", reason: "x" } },
    });
    await settle();

    restartButton(root).click();
    await settle();

    expect(root.textContent).toContain(texts.general.restart.refused);
  });

  it("waits for the core's theme before the switch can move", async () => {
    const { root } = mount({ status: new Error("no core") });
    await settle();
    expect(find<HTMLInputElement>(root, "input[role=switch]").disabled).toBe(true);
    expect(root.textContent).toContain("Jarvis n'a pas pu lire le thème en cours.");
  });

  /** The list of « Barre des fonctions ». */
  function barList(root: HTMLElement): HTMLSelectElement {
    const label = [...root.querySelectorAll("label")].find((one) => one.textContent === texts.functionBar.title);
    if (label === undefined) throw new Error("no row Barre des fonctions");
    return find<HTMLSelectElement>(root, `#${CSS.escape(label.htmlFor)}`);
  }

  function pick(select: HTMLSelectElement, value: string): void {
    select.value = value;
    select.dispatchEvent(new Event("change", { bubbles: true }));
  }

  it("moves the bar of functions to the side chosen, sent whole at the revision read", async () => {
    const read = settings({ revision: 7 });
    const { root, sent } = mount({
      "settings.get": { status: "settings", settings: read },
      "settings.update": { status: "accepted" },
    });
    await settle();
    const list = barList(root);
    expect([...list.options].map((o) => o.textContent)).toEqual(["À gauche", "En haut", "À droite"]);
    expect(list.value).toBe("left");

    pick(list, "right");
    await settle();

    expect(sent).toContainEqual({ type: "settings.update", settings: { ...read, functionBar: "right" } });
    expect(barList(root).value).toBe("right");
    // Both rows read the settings on mount, and the bar reads them again after
    // the change, so the next one is sent at the new revision.
    expect(sent.filter((c) => c.type === "settings.get")).toHaveLength(3);
  });

  it("leaves the bar where the core keeps it when the change is refused", async () => {
    const { root } = mount({
      "settings.get": { status: "settings", settings: settings({ functionBar: "top" }) },
      "settings.update": { status: "rejected", error: { code: "conflict", current: 2 } },
    });
    await settle();

    pick(barList(root), "left");
    await settle();

    expect(barList(root).value).toBe("top");
    expect(root.textContent).toContain(texts.functionBar.refused.conflict);
  });
});

describe("the language of the bar's sides", () => {
  it("follows a change while the section is open", async () => {
    const { root } = mount({});
    await settle();
    setLanguage("en");
    flushSync();
    expect([...root.querySelectorAll("option")].map((option) => option.textContent)).toContain("Left");
    setLanguage("fr");
  });
});

describe("the refusals on screen", () => {
  it("follow a change of language", async () => {
    const { root } = mount({
      "onboarding.restart": { status: "rejected", error: { code: "onboarding_refused", step: "welcome", reason: "x" } },
      "theme.select": { status: "rejected", error: { code: "invalid_argument", reason: "x" } },
    });
    await settle();
    click(root, "Thème clair");
    await settle();
    [...root.querySelectorAll("button")].find((one) => one.textContent?.trim() === texts.general.restart.action)?.click();
    await settle();
    const french = [texts.theme.refused, texts.general.restart.refused];
    for (const sentence of french) expect(root.textContent).toContain(sentence);

    setLanguage("en");
    flushSync();

    for (const sentence of [texts.theme.refused, texts.general.restart.refused]) expect(root.textContent).toContain(sentence);
    for (const sentence of french) expect(root.textContent).not.toContain(sentence);
    setLanguage("fr");
  });
});

describe("the language row", () => {
  it("is shown in « Général » with the languages of the core's settings", async () => {
    const read = settings({ revision: 7 });
    const { root } = mount({ "settings.get": { status: "settings", settings: read } });
    await settle();
    const label = [...root.querySelectorAll("label")].find((one) => one.textContent === texts.language.title);
    expect(label).toBeDefined();
    const list = find<HTMLSelectElement>(root, `#${CSS.escape(label?.htmlFor ?? "")}`);
    expect([...list.options].map((option) => option.value)).toEqual([...LANGUAGES]);
    expect(list.value).toBe(read.language);
  });
});
