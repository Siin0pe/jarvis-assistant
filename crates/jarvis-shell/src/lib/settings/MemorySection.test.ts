// @vitest-environment happy-dom
// « Mémoire » against a fake core (mockup « Écoute et mémoire »'s
// right column): the items of `memory.list` with their dates, the count of
// the page against the core's total, « Modifier » at the keyboard, « Oublier »,
// the confirmed « Tout effacer », and « Retenir tes demandes ».
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { CoreSettings } from "../protocol/CoreSettings";
import type { MemoryCursor } from "../protocol/MemoryCursor";
import type { MemoryItem } from "../protocol/MemoryItem";
import settingsFixture from "../protocol/fixtures/outcomes/settings.get.json";
import { HudStore } from "../stores/hud.svelte";
import { texts } from "../texts";
import { find, render } from "../ui/test/mount";
import { MEMORY_PAGE_SIZE } from "./memory";
import MemorySection from "./MemorySection.svelte";

const SETTINGS = (settingsFixture as Extract<CommandOutcome, { status: "settings" }>).settings;

/** A local noon of November 2026, as the machine's calendar reads it. */
const at = (day: number) => new Date(2026, 10, day, 12).getTime();

const item = (id: string, content: string, day: number): MemoryItem => ({
  id,
  kind: "request",
  content,
  sourceSession: null,
  createdAtMs: at(day),
});

const page = (items: MemoryItem[], total: number, next: MemoryCursor | null): CommandOutcome => ({
  status: "memory",
  items,
  total,
  next,
});

const CURSOR: MemoryCursor = { createdAtMs: at(26), id: "m2" };

interface Answers {
  /** The answers to `memory.list`, in order; the last one answers every later call. */
  lists?: CommandOutcome[];
  forget?: CommandOutcome;
  correct?: CommandOutcome;
  clear?: CommandOutcome;
  update?: CommandOutcome;
}

/**
 * A core that reads `SETTINGS` and `answers.lists`, accepts every change
 * unless `answers` says otherwise, and raises the settings' revision as the
 * core does on an accepted `settings.update`.
 */
function core(answers: Answers = {}): { send: Send; sent: Command[] } {
  const sent: Command[] = [];
  let settings: CoreSettings = SETTINGS;
  const lists = [...(answers.lists ?? [page([], 0, null)])];
  const nextList = () => (lists.length > 1 ? lists.shift() : lists[0]) as CommandOutcome;
  const send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    switch (command.type) {
      case "settings.get":
        return { status: "settings", settings };
      case "settings.update": {
        const answer = answers.update ?? { status: "accepted" };
        if (answer.status === "accepted") settings = { ...command.settings, revision: command.settings.revision + 1 };
        return answer;
      }
      case "memory.list":
        return nextList();
      case "memory.forget":
        return answers.forget ?? { status: "accepted" };
      case "memory.update":
        return answers.correct ?? { status: "accepted" };
      case "memory.clear":
        return answers.clear ?? { status: "accepted" };
      default:
        return { status: "rejected", error: { code: "unavailable", command: command.type } };
    }
  });
  return { send, sent };
}

async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

async function mounted(
  send: Send,
  store = new HudStore({ now: () => 0 }),
  now = new Date(2026, 11, 1, 9, 42).getTime(),
): Promise<HTMLElement> {
  const root = render(MemorySection, { hud: store.state, send, clock: { now: () => now } });
  await settle();
  return root;
}

/** The row of one memory, by the text it shows. */
function row(root: HTMLElement, content: string): HTMLElement {
  const found = [...root.querySelectorAll<HTMLElement>("li.item")].find((li) =>
    li.querySelector(".title")?.textContent?.includes(content),
  );
  if (!found) throw new Error(`no row ${content}`);
  return found;
}

/** The button whose text is `label`. */
function button(root: HTMLElement, label: string): HTMLButtonElement {
  const found = [...root.querySelectorAll("button")].find((b) => b.textContent?.trim() === label);
  if (!found) throw new Error(`no button ${label}`);
  return found;
}

const contents = (root: HTMLElement) => [...root.querySelectorAll("li.item")].map((li) => li.querySelector(".title")?.textContent);

const memoryListCalls = (sent: Command[]) => sent.filter((c) => c.type === "memory.list");

describe("MemorySection", () => {
  it("shows the items newest first, each with its date, and the core's count", async () => {
    const items = [item("m1", "Tu prépares le partiel de droit", 28), item("m2", "Tes mails pro se terminent par « Bien cordialement »", 26)];
    const { send, sent } = core({ lists: [page(items, 2, null)] });
    const root = await mounted(send);

    expect(contents(root)).toEqual(items.map((i) => i.content));
    expect(row(root, "partiel").textContent).toContain("Retenu le 28 novembre");
    expect(find(root, ".count").textContent).toBe("2 souvenirs affichés sur 2");
    expect(memoryListCalls(sent)[0]).toEqual({ type: "memory.list", after: null, limit: MEMORY_PAGE_SIZE });
  });

  it("names a memory's date against the HUD's clock, with its year when it is another", async () => {
    const { send } = core({ lists: [page([item("m1", "un", 28)], 1, null)] });
    const root = await mounted(send, new HudStore({ now: () => 0 }), new Date(2027, 0, 15, 12).getTime());

    expect(row(root, "un").textContent).toContain("Retenu le 28 novembre 2026");
  });

  it("shows the items loaded against the core's total, never the total as a count of pages", async () => {
    const { send } = core({ lists: [page([item("m1", "un", 28), item("m2", "deux", 26)], 38, CURSOR)] });
    const root = await mounted(send);
    expect(find(root, ".count").textContent).toBe("2 souvenirs affichés sur 38");
  });

  it("loads the next page after the cursor, then stops at the last", async () => {
    const { send, sent } = core({
      lists: [page([item("m1", "un", 28), item("m2", "deux", 26)], 38, CURSOR), page([item("m3", "trois", 18)], 38, null)],
    });
    const root = await mounted(send);
    button(root, "Afficher plus").click();
    await settle();

    expect(memoryListCalls(sent)[1]).toEqual({ type: "memory.list", after: CURSOR, limit: MEMORY_PAGE_SIZE });
    expect(contents(root)).toEqual(["un", "deux", "trois"]);
    expect(find(root, ".count").textContent).toBe("3 souvenirs affichés sur 38");
    expect([...root.querySelectorAll("button")].some((b) => b.textContent?.trim() === "Afficher plus")).toBe(false);
  });

  it("forgets one memory, taking it off the list and the count", async () => {
    const { send, sent } = core({ lists: [page([item("m1", "un", 28), item("m2", "deux", 26)], 2, null)] });
    const root = await mounted(send);

    button(row(root, "un"), "Oublier").click();
    await settle();

    expect(sent.find((c) => c.type === "memory.forget")).toEqual({ type: "memory.forget", id: "m1" });
    expect(contents(root)).toEqual(["deux"]);
    expect(find(root, ".count").textContent).toBe("1 souvenir affiché sur 1");
    expect(find(root, ".live").textContent).toContain("Souvenir oublié.");
  });

  it("moves the focus to the next row after forgetting one", async () => {
    const { send } = core({ lists: [page([item("m1", "un", 28), item("m2", "deux", 26)], 2, null)] });
    const root = await mounted(send);

    const forget = button(row(root, "un"), "Oublier");
    forget.focus();
    forget.click();
    await settle();

    expect(document.activeElement).toBe(button(row(root, "deux"), "Modifier"));
  });

  it("moves the focus to the row before after forgetting the last one", async () => {
    const { send } = core({ lists: [page([item("m1", "un", 28), item("m2", "deux", 26)], 2, null)] });
    const root = await mounted(send);

    const forget = button(row(root, "deux"), "Oublier");
    forget.focus();
    forget.click();
    await settle();

    expect(document.activeElement).toBe(button(row(root, "un"), "Modifier"));
  });

  it("moves the focus to the settings switch once the list is empty", async () => {
    const { send } = core({ lists: [page([item("m1", "un", 28)], 1, null)] });
    const root = await mounted(send);

    const forget = button(row(root, "un"), "Oublier");
    forget.focus();
    forget.click();
    await settle();

    expect(contents(root)).toEqual([]);
    expect(document.activeElement).toBe(setting(root));
  });

  it("waits for the next page before giving the focus back in the list", async () => {
    const { send } = core({
      lists: [
        page([item("m1", "un", 28)], 2, CURSOR),
        page([item("m2", "deux", 26)], 1, null),
      ],
    });
    const root = await mounted(send);

    const forget = button(row(root, "un"), "Oublier");
    forget.focus();
    forget.click();
    await settle();

    expect(contents(root)).toEqual(["deux"]);
    expect(document.activeElement).toBe(button(row(root, "deux"), "Modifier"));
  });

  it("keeps a memory the core cannot forget, and says why", async () => {
    const { send } = core({
      lists: [page([item("m1", "un", 28)], 1, null)],
      forget: { status: "rejected", error: { code: "memory_unavailable" } },
    });
    const root = await mounted(send);

    button(row(root, "un"), "Oublier").click();
    await settle();

    expect(contents(root)).toEqual(["un"]);
    expect(find(root, ".live").textContent).toContain("La mémoire ne peut pas être modifiée pour l'instant.");
  });

  it("takes off a memory the core no longer has", async () => {
    const { send } = core({
      lists: [page([item("m1", "un", 28), item("m2", "deux", 26)], 2, null)],
      forget: { status: "rejected", error: { code: "unknown_memory_item", id: "m1" } },
    });
    const root = await mounted(send);

    const forget = button(row(root, "un"), "Oublier");
    forget.focus();
    forget.click();
    await settle();

    expect(contents(root)).toEqual(["deux"]);
    expect(find(root, ".count").textContent).toBe("1 souvenir affiché sur 1");
    expect(find(root, ".live").textContent).toContain("Ce souvenir n'existe plus.");
    expect(document.activeElement).toBe(button(row(root, "deux"), "Modifier"));
  });

  it("never says the memory is empty while older items could not be loaded", async () => {
    const { send } = core({
      lists: [page([item("m1", "un", 28)], 2, CURSOR), { status: "rejected", error: { code: "memory_unavailable" } }],
    });
    const root = await mounted(send);

    button(row(root, "un"), "Oublier").click();
    await settle();

    expect(root.textContent).not.toContain("Aucun souvenir pour l'instant.");
    expect(root.textContent).toContain("Jarvis n'a pas pu charger les souvenirs plus anciens.");
    expect(button(root, "Afficher plus").disabled).toBe(false);
  });

  it("does not list erased items again when a page asked before the clear arrives after it", async () => {
    const { send } = core({ lists: [page([item("m1", "un", 28)], 2, CURSOR)] });
    let arrive: (outcome: CommandOutcome) => void = () => {};
    const late: Send = (command) =>
      command.type === "memory.list" && command.after !== null
        ? new Promise((resolve) => (arrive = resolve))
        : send(command);
    const root = await mounted(late);

    button(root, "Afficher plus").click();
    button(root, "Tout effacer").click();
    await settle();
    button(root, "Effacer définitivement").click();
    await settle();
    arrive(page([item("m2", "deux", 26)], 2, null));
    await settle();

    expect(contents(root)).toEqual([]);
    expect(root.textContent).toContain("Aucun souvenir pour l'instant.");
  });

  it("asks about a single memory in the singular", async () => {
    const { send } = core({ lists: [page([item("m1", "un", 28)], 1, null)] });
    const root = await mounted(send);

    button(root, "Tout effacer").click();
    await settle();

    expect(root.textContent).toContain("Effacer ce souvenir ? C'est irréversible.");
  });

  it("clears everything only once the confirmation is accepted", async () => {
    const { send, sent } = core({ lists: [page([item("m1", "un", 28), item("m2", "deux", 26)], 2, null)] });
    const root = await mounted(send);

    button(root, "Tout effacer").click();
    await settle();
    expect(sent.some((c) => c.type === "memory.clear")).toBe(false);
    expect(root.textContent).toContain("Effacer les 2 souvenirs ? C'est irréversible.");

    button(root, "Effacer définitivement").click();
    await settle();

    expect(sent.filter((c) => c.type === "memory.clear")).toHaveLength(1);
    expect(root.querySelectorAll("li.item")).toHaveLength(0);
    expect(root.querySelector(".count")).toBeNull();
    expect(root.textContent).toContain("Aucun souvenir pour l'instant.");
    expect(find(root, ".live").textContent).toContain("Tous les souvenirs sont effacés.");
  });

  it("marks clearing as waiting without disabling the buttons", async () => {
    let answer: (outcome: CommandOutcome) => void = () => {};
    const { send: base } = core({ lists: [page([item("m1", "un", 28)], 1, null)] });
    const calls: Command[] = [];
    const send: Send = vi.fn((command: Command) => {
      calls.push(command);
      return command.type === "memory.clear" ? new Promise<CommandOutcome>((resolve) => (answer = resolve)) : base(command);
    });
    const root = await mounted(send);

    button(root, "Tout effacer").click();
    await settle();
    const confirm = button(root, "Effacer définitivement");
    const cancel = button(root, "Annuler");
    confirm.click();
    flushSync();
    // `disabled` on the button just pressed throws its focus to `<body>`.
    expect(confirm.getAttribute("aria-disabled")).toBe("true");
    expect(confirm.hasAttribute("disabled")).toBe(false);
    expect(cancel.getAttribute("aria-disabled")).toBe("true");
    expect(cancel.hasAttribute("disabled")).toBe(false);
    cancel.click();
    flushSync();
    expect(root.textContent).toContain("Effacer ce souvenir ?");
    confirm.click();
    flushSync();
    expect(calls.filter((c) => c.type === "memory.clear")).toHaveLength(1);
    answer({ status: "accepted" });
    await settle();
  });

  it("clears nothing when the confirmation is cancelled", async () => {
    const { send, sent } = core({ lists: [page([item("m1", "un", 28)], 1, null)] });
    const root = await mounted(send);

    button(root, "Tout effacer").click();
    await settle();
    button(root, "Annuler").click();
    await settle();

    expect(sent.some((c) => c.type === "memory.clear")).toBe(false);
    expect(contents(root)).toEqual(["un"]);
    expect(root.textContent).not.toContain("Effacer ce souvenir");
  });

  it("says there is no memory yet, and offers nothing to erase", async () => {
    const { send } = core({ lists: [page([], 0, null)] });
    const root = await mounted(send);
    expect(root.textContent).toContain("Aucun souvenir pour l'instant.");
    expect([...root.querySelectorAll("button")].some((b) => b.textContent?.trim() === "Tout effacer")).toBe(false);
  });

  it("says the memory cannot be read, and reads it again on « Réessayer »", async () => {
    const { send } = core({
      lists: [
        { status: "rejected", error: { code: "memory_unavailable" } },
        page([item("m1", "un", 28)], 1, null),
      ],
    });
    const root = await mounted(send);

    expect(root.textContent).toContain("Jarvis n'a pas pu lire les souvenirs.");
    button(root, "Réessayer").click();
    await settle();

    expect(contents(root)).toEqual(["un"]);
  });

  it("turns « Retenir tes demandes » off with the settings read", async () => {
    const { send, sent } = core();
    const root = await mounted(send);
    const checkbox = setting(root);
    expect(checkbox.checked).toBe(true);

    checkbox.click();
    await settle();

    expect(sent.filter((c) => c.type === "settings.update").at(-1)?.settings).toEqual({ ...SETTINGS, memory: false } satisfies CoreSettings);
    expect(setting(root).checked).toBe(false);
  });

  it("applies a second press of the switch made before the first one is answered", async () => {
    const { send, sent } = core();
    const root = await mounted(send);
    setting(root).click();
    setting(root).click();
    await settle();
    await settle();
    const updates = sent.filter((c): c is Extract<Command, { type: "settings.update" }> => c.type === "settings.update");
    expect(updates.map((u) => u.settings.revision)).toEqual([SETTINGS.revision, SETTINGS.revision + 1]);
  });

  it("takes « turned off » back when the switch is on again before the first press ends", async () => {
    const answers = core().send;
    let release = () => {};
    const held = new Promise<void>((resolve) => (release = resolve));
    let reads = 0;
    const send: Send = async (command) => {
      if (command.type === "settings.get" && ++reads === 2) await held;
      return answers(command);
    };
    const root = await mounted(send);
    setting(root).click();
    await settle();
    setting(root).click();
    release();
    await settle();
    await settle();
    expect(setting(root).checked).toBe(true);
    expect(find(root, ".live").textContent).not.toContain(texts.memory.turnedOff);
  });

  it("keeps a refusal said when the press queued behind it is taken", async () => {
    let updates = 0;
    let settings: CoreSettings = { ...SETTINGS, memory: false };
    const answers = core().send;
    const send: Send = async (command) => {
      if (command.type === "settings.get") return { status: "settings", settings };
      if (command.type !== "settings.update") return answers(command);
      if (++updates === 1) return { status: "rejected", error: { code: "invalid_argument", reason: "x" } };
      settings = { ...command.settings, revision: settings.revision + 1 };
      return { status: "accepted" };
    };
    const root = await mounted(send);
    setting(root).click();
    // The switch is put back on screen before the second press.
    flushSync();
    setting(root).click();
    await settle();
    await settle();
    expect(setting(root).checked).toBe(true);
    expect(find(root, ".live").textContent).toContain(texts.memory.refused.invalid);
  });

  it("puts the switch back and says so when the core refuses the setting", async () => {
    const { send } = core({ update: { status: "rejected", error: { code: "conflict", current: SETTINGS.revision + 1 } } });
    const root = await mounted(send);

    setting(root).click();
    await settle();

    expect(setting(root).checked).toBe(true);
    expect(find(root, ".live").textContent).toContain("Les réglages ont changé entre-temps");
  });
});

/** Opens the field of the memory `content`, once focused. */
async function correct(root: HTMLElement, content: string): Promise<HTMLInputElement> {
  button(row(root, content), "Modifier").click();
  await settle();
  return find<HTMLInputElement>(root, "li.item input");
}

/** Types `text` in `field`, then presses `key` there. */
async function type(field: HTMLInputElement, text: string, key: string): Promise<KeyboardEvent> {
  field.value = text;
  field.dispatchEvent(new Event("input", { bubbles: true }));
  const event = new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true });
  field.dispatchEvent(event);
  await settle();
  return event;
}

describe("MemorySection, correcting a memory", () => {
  const two = () => page([item("m1", "un", 28), item("m2", "deux", 26)], 2, null);

  it("saves the typed text on Enter, keeps the date, and gives the focus back", async () => {
    const { send, sent } = core({ lists: [two()] });
    const root = await mounted(send);
    const field = await correct(root, "un");
    expect(document.activeElement).toBe(field);
    expect(field.value).toBe("un");

    await type(field, "trois", "Enter");

    expect(sent.find((c) => c.type === "memory.update")).toEqual({ type: "memory.update", id: "m1", content: "trois" });
    expect(contents(root)).toEqual(["trois", "deux"]);
    expect(row(root, "trois").textContent).toContain("Retenu le 28 novembre");
    expect(document.activeElement).toBe(button(row(root, "trois"), "Modifier"));
    expect(find(root, ".live").textContent).toContain("Souvenir modifié.");
  });

  it("cancels on Escape without letting the window close the settings", async () => {
    const { send, sent } = core({ lists: [two()] });
    const root = await mounted(send);

    const escape = await type(await correct(root, "un"), "trois", "Escape");

    expect(escape.defaultPrevented).toBe(true);
    expect(sent.some((c) => c.type === "memory.update")).toBe(false);
    expect(contents(root)).toEqual(["un", "deux"]);
    expect(document.activeElement).toBe(button(row(root, "un"), "Modifier"));
  });

  it("cancels on Escape from a button of the row too", async () => {
    const { send } = core({ lists: [two()] });
    const root = await mounted(send);
    await correct(root, "un");

    const escape = new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
    button(find(root, "li.item"), "Enregistrer").dispatchEvent(escape);
    await settle();

    expect(escape.defaultPrevented).toBe(true);
    expect(contents(root)).toEqual(["un", "deux"]);
  });

  it("keeps the typed text and says why when the core refuses it", async () => {
    const { send } = core({ lists: [two()], correct: { status: "rejected", error: { code: "memory_item_exists" } } });
    const root = await mounted(send);
    const field = await correct(root, "un");

    await type(field, "deux", "Enter");

    expect(field.isConnected).toBe(true);
    expect(field.value).toBe("deux");
    expect(field.getAttribute("aria-invalid")).toBe("true");
    expect(find(root, '[role="alert"]').textContent).toBe("Jarvis retient déjà ce texte dans un autre souvenir.");
  });

  it("says the core's own reason for a text it does not take", async () => {
    const reason = "Ce texte est trop long : raccourcis-le.";
    const { send } = core({ lists: [two()], correct: { status: "rejected", error: { code: "invalid_argument", reason } } });
    const root = await mounted(send);

    await type(await correct(root, "un"), "trois", "Enter");

    expect(find(root, '[role="alert"]').textContent).toBe(reason);
  });

  it("takes off a memory the core no longer has, the focus staying in the list", async () => {
    const { send } = core({
      lists: [two()],
      correct: { status: "rejected", error: { code: "unknown_memory_item", id: "m1" } },
    });
    const root = await mounted(send);

    await type(await correct(root, "un"), "trois", "Enter");

    expect(contents(root)).toEqual(["deux"]);
    expect(find(root, ".live").textContent).toContain("Ce souvenir n'existe plus.");
    expect(document.activeElement).toBe(button(row(root, "deux"), "Modifier"));
  });

  it("shows a procedure with its task heading and keeps that task when edited", async () => {
    const procedure: MemoryItem = {
      id: "p1",
      kind: "procedure",
      task: "fiche de révision",
      content: "Fais d'abord un plan, puis ajoute des exemples.",
      sourceSession: null,
      createdAtMs: at(28),
    };
    const { send, sent } = core({ lists: [page([procedure], 1, null)] });
    const root = await mounted(send);

    const entry = row(root, "Fais d'abord un plan");
    expect(entry.querySelector(".eyebrow")?.textContent).toBe("Procédure · fiche de révision");

    const field = await correct(root, "Fais d'abord un plan");
    expect(find(root, "li.item .eyebrow").textContent).toBe("Procédure · fiche de révision");

    await type(field, "Fais un plan, des exemples et un résumé.", "Enter");

    expect(sent.find((c) => c.type === "memory.update")).toEqual({
      type: "memory.update",
      id: "p1",
      content: "Fais un plan, des exemples et un résumé.",
    });
    const updated = row(root, "un résumé");
    expect(updated.querySelector(".eyebrow")?.textContent).toBe("Procédure · fiche de révision");
  });
});

/** The checkbox of « Retenir tes demandes », by its label. */
function setting(root: HTMLElement): HTMLInputElement {
  const label = [...root.querySelectorAll("label")].find((l) => l.textContent?.trim() === "Retenir tes demandes");
  if (!label) throw new Error("no setting row");
  return find<HTMLInputElement>(root, `#${CSS.escape(label.htmlFor)}`);
}
