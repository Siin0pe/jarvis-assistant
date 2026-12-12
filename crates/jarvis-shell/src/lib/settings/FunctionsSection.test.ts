// @vitest-environment happy-dom
// « Fonctions » against a fake core (JAR-154): a plugin switched off and on,
// a refusal, the section before the plugin host, and the light theme.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { CoreStatus } from "../protocol/CoreStatus";
import type { Event } from "../protocol/Event";
import type { PluginInfo } from "../protocol/PluginInfo";
import { HudStore } from "../stores/hud.svelte";
import { texts } from "../texts";
import { find, render } from "../ui/test/mount";
import FunctionsSection from "./FunctionsSection.svelte";
import { ThemeChoice } from "./theme.svelte";

const plugin = (
  id: string,
  name: string,
  permissions: PluginInfo["manifest"]["plugin"]["permissions"] = ["network"],
  hosts: string[] = ["api.search.brave.com"],
): PluginInfo => ({
  manifest: {
    plugin: {
      id,
      name,
      description: `${name} fait une chose.`,
      version: "0.1.0",
      api: "1",
      defaultEnabled: true,
      permissions,
      hosts,
    },
    engine: null,
    front: null,
    interface: null,
    settings: [],
  },
  state: { status: "running" },
});

const LIST: CommandOutcome = { status: "plugins", plugins: [plugin("jarvis.websearch", "Recherche web")] };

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

function mount(answers: Answers): { root: HTMLElement; sent: Command[]; store: HudStore; theme: ThemeChoice } {
  const store = new HudStore({ now: () => 0 });
  const { send, sent } = core({ status: STATUS, ...answers });
  const theme = new ThemeChoice(send);
  void theme.load();
  const root = render(FunctionsSection, { hud: store.state, send, theme });
  return { root, sent, store, theme };
}

function publish(store: HudStore, event: Event): void {
  const seq = (store.state.seq ?? 0) + 1;
  store.receive({ seq, tsMs: seq, turnId: null, event });
  flushSync();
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

describe("FunctionsSection", () => {
  it("shows each plugin from its manifest, with its reach in amber", async () => {
    const { root } = mount({ "plugin.list": LIST });
    await settle();
    // This core has no `autostart.get`: no switch is drawn for it (JAR-247).
    expect(switches(root)).toEqual({ "Recherche web": true, "Thème clair": false });
    expect(root.textContent).toContain("Recherche web fait une chose.");
    expect(find(root, ".note.outside").textContent).toBe("Se connecte à api.search.brave.com");
  });

  it("shows a mail or agenda plugin as leaving the computer, in amber (spec §5, principle 5)", async () => {
    const mail = plugin("jarvis.mail", "Mail", ["mail"], []);
    const agenda = plugin("jarvis.agenda", "Agenda", ["agenda"], []);
    const { root } = mount({ "plugin.list": { status: "plugins", plugins: [mail, agenda] } });
    await settle();
    const notes = [...root.querySelectorAll(".note")];
    expect(notes.map((note) => note.textContent)).toEqual(["Se connecte à internet", "Se connecte à internet"]);
    expect(notes.every((note) => note.classList.contains("outside"))).toBe(true);
    expect(root.textContent).not.toContain("Reste sur cet ordinateur");
  });

  it("disables a plugin, keeps the core's answer, then follows plugin.state", async () => {
    const { root, sent, store } = mount({ "plugin.list": LIST, "plugin.disable": { status: "accepted" } });
    await settle();
    click(root, "Recherche web");
    await settle();
    expect(sent.at(-1)).toEqual({ type: "plugin.disable", pluginId: "jarvis.websearch" });
    expect(switches(root)["Recherche web"]).toBe(false);

    // The core then turns it back on (a later enable, say): its event wins.
    publish(store, { type: "plugin.state", pluginId: "jarvis.websearch", state: { status: "starting" } });
    expect(switches(root)["Recherche web"]).toBe(true);
    expect(root.textContent).toContain("Démarrage…");
  });

  it("puts the switch back and says why when the core refuses", async () => {
    const { root } = mount({
      "plugin.list": LIST,
      "plugin.disable": { status: "rejected", error: { code: "unknown_plugin", pluginId: "jarvis.websearch" } },
    });
    await settle();
    click(root, "Recherche web");
    await settle();
    expect(switches(root)["Recherche web"]).toBe(true);
    expect(root.textContent).toContain("Cette fonction n'existe plus.");
  });

  it("says in one line that the functions are not there while the core lists none", async () => {
    const { root } = mount({});
    await settle();
    expect(find(root, "p.note").textContent).toBe("Les fonctions ne sont pas disponibles.");
    expect(Object.keys(switches(root))).toEqual(["Thème clair"]);
  });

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
      (one) => one.textContent?.trim() === texts.functions.restart.action,
    );
    if (found === undefined) throw new Error("nothing says Relancer l'accueil");
    return found;
  }

  it("offers « Relancer l'accueil », which asks the core to reopen the journey", async () => {
    const { root, sent } = mount({
      "plugin.list": LIST,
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
      "plugin.list": LIST,
      "onboarding.restart": { status: "rejected", error: { code: "onboarding_refused", step: "welcome", reason: "x" } },
    });
    await settle();

    restartButton(root).click();
    await settle();

    expect(root.textContent).toContain(texts.functions.restart.refused);
  });

  it("waits for the core's theme before the switch can move", async () => {
    const { root } = mount({ status: new Error("no core") });
    await settle();
    expect(find<HTMLInputElement>(root, "input[role=switch]").disabled).toBe(true);
    expect(root.textContent).toContain("Le thème en cours n'a pas pu être lu.");
  });
});
