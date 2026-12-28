// @vitest-environment happy-dom
// « Langue » against a fake core that keeps the settings it accepts.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import { LANGUAGES } from "../i18n";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { CoreSettings } from "../protocol/CoreSettings";
import { HudStore } from "../stores/hud.svelte";
import { settings } from "../stores/test/settings";
import { texts } from "../texts";
import { find, render } from "../ui/test/mount";
import LanguageRow from "./LanguageRow.svelte";

interface Core {
  root: HTMLElement;
  held: CoreSettings;
  sent: Command[];
  store: HudStore;
}

async function open(
  answers: Partial<Record<Command["type"], (command: Command) => Promise<CommandOutcome>>> = {},
  start: Partial<CoreSettings> = {},
): Promise<Core> {
  const store = new HudStore({ now: () => 0 });
  const core: Core = { root: document.body, held: settings({ revision: 7, ...start }), sent: [], store };
  const send = vi.fn<Send>(async (command) => {
    core.sent.push(command);
    const answer = answers[command.type];
    if (answer !== undefined) return answer(command);
    if (command.type === "settings.get") return { status: "settings", settings: core.held };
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
  core.root = render(LanguageRow, { hud: store.state, send });
  await settle();
  return core;
}

async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

function select(root: HTMLElement): HTMLSelectElement {
  const label = [...root.querySelectorAll("label")].find((one) => one.textContent === texts.language.title);
  if (label === undefined) throw new Error(`no row ${texts.language.title}`);
  return find<HTMLSelectElement>(root, `#${CSS.escape(label.htmlFor)}`);
}

async function pick(root: HTMLElement, language: string): Promise<void> {
  const list = select(root);
  list.value = language;
  list.dispatchEvent(new Event("change", { bubbles: true }));
  await settle();
}

describe("the language setting", () => {
  it("lists the languages of Lang's single declaration and sends the one chosen", async () => {
    const core = await open();
    const before = core.held;
    const list = select(core.root);
    expect([...list.options].map((option) => [option.value, option.textContent])).toEqual(
      LANGUAGES.map((language) => [language, texts.languages.name(language)]),
    );
    const chosen = LANGUAGES.find((language) => language !== before.language);
    if (chosen === undefined) throw new Error("only one language");
    await pick(core.root, chosen);
    expect(core.sent).toContainEqual({
      type: "settings.update",
      settings: { ...before, language: chosen },
    });
    expect(select(core.root).value).toBe(chosen);
  });

  it("keeps the core's language and says why when the change is refused", async () => {
    // happy-dom matches `:checked` on inputs alone, so Svelte's binding reads
    // the first option whatever is picked: the pick has to be that one.
    const [first, held] = LANGUAGES;
    if (first === undefined || held === undefined) throw new Error("only one language");
    const core = await open(
      {
        "settings.update": async () => ({
          status: "rejected",
          error: { code: "invalid_argument", reason: "x" },
        }),
      },
      { language: held },
    );
    await pick(core.root, first);
    expect(core.sent).toContainEqual({
      type: "settings.update",
      settings: { ...core.held, language: first },
    });
    expect(select(core.root).value).toBe(held);
    expect(core.root.textContent).toContain(texts.voice.refused.other);
  });

  it("follows the settings the core publishes", async () => {
    const core = await open();
    const chosen = LANGUAGES.find((language) => language !== core.held.language);
    if (chosen === undefined) throw new Error("only one language");
    core.store.receive({
      seq: 1,
      tsMs: 1,
      turnId: null,
      event: { type: "settings.changed", settings: { ...core.held, revision: 8, language: chosen } },
    });
    flushSync();
    expect(select(core.root).value).toBe(chosen);
  });

  it("waits for the settings and says when they cannot be read", async () => {
    const core = await open({
      "settings.get": async () => ({
        status: "rejected",
        error: { code: "unavailable", command: "settings.get" },
      }),
    });
    expect(select(core.root).disabled).toBe(true);
    expect(core.root.textContent).toContain(texts.language.unknown);
  });
});
