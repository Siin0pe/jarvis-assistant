// @vitest-environment happy-dom
// « Général » against a fake core: the theme, dark or light, « Relancer
// l'accueil » and the language.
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

/** The theme's choice named `label`. */
function choice(root: HTMLElement, label: string): HTMLButtonElement {
  const found = [...root.querySelectorAll<HTMLButtonElement>("[role=group] button")].find(
    (one) => one.textContent?.trim() === label,
  );
  if (found === undefined) throw new Error(`no choice ${label}`);
  return found;
}

/** The theme's choice the group holds. */
const held = (root: HTMLElement): string | undefined =>
  root.querySelector("[role=group] button[aria-pressed=true]")?.textContent?.trim();

function click(root: HTMLElement, label: string): void {
  choice(root, label).click();
  flushSync();
}

describe("GeneralSection", () => {
  it("asks the core for the light theme and keeps the plugin colors in use", async () => {
    const { root, sent, theme } = mount({ "theme.select": { status: "accepted" } });
    await settle();
    theme.follow({ pluginId: "jarvis.neon", appearance: "dark" });
    flushSync();
    expect(held(root)).toBe("Sombre");
    click(root, "Clair");
    await settle();
    expect(sent.at(-1)).toEqual({ type: "theme.select", theme: { pluginId: "jarvis.neon", appearance: "light" } });
    expect(theme.appearance).toBe("light");
    expect(held(root)).toBe("Clair");
  });

  it("marks the theme's choices waiting with aria-disabled, and sends once while a change is on its way", async () => {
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
    click(root, "Clair");
    expect(choice(root, "Clair").getAttribute("aria-disabled")).toBe("true");
    expect(choice(root, "Clair").hasAttribute("disabled")).toBe(false);
    click(root, "Clair");
    expect(sent.filter((command) => command.type === "theme.select")).toHaveLength(1);
    answer({ status: "accepted" });
    await settle();
  });

  it("keeps the theme when the core refuses it", async () => {
    const { root, theme } = mount({
      "theme.select": { status: "rejected", error: { code: "invalid_argument", reason: "x" } },
    });
    await settle();
    click(root, "Clair");
    await settle();
    expect(theme.appearance).toBe("dark");
    expect(held(root)).toBe("Sombre");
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

  it("waits for the core's theme before a choice can be made", async () => {
    const { root, sent } = mount({ status: new Error("no core") });
    await settle();
    expect(choice(root, "Clair").getAttribute("aria-disabled")).toBe("true");
    click(root, "Clair");
    expect(sent.map((command) => command.type)).not.toContain("theme.select");
    expect(root.textContent).toContain("Jarvis n'a pas pu lire le thème en cours.");
  });
});

describe("the refusals on screen", () => {
  it("follow a change of language", async () => {
    const { root } = mount({
      "onboarding.restart": { status: "rejected", error: { code: "onboarding_refused", step: "welcome", reason: "x" } },
      "theme.select": { status: "rejected", error: { code: "invalid_argument", reason: "x" } },
    });
    await settle();
    click(root, "Clair");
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
