// @vitest-environment happy-dom
// « Général » against a fake core: the light theme and « Relancer l'accueil ».
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { CoreStatus } from "../protocol/CoreStatus";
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
  const root = render(GeneralSection, { send, theme });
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
          steps: ["welcome", "machine", "model", "voice", "microphone", "download", "ready"],
          step: "welcome",
          open: true,
          relaunched: true,
          machine: null,
          models: [],
          profileChosen: false,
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
});
