// @vitest-environment happy-dom
// The history screen against the demo's recorded history: the days, the
// first conversation open, the search and its scope, the empty and
// unreadable states, and the buttons that wait for the core.
import { flushSync } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import { loadExchanges, replayed } from "../demo/exchanges";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { Turn } from "../protocol/Turn";
import { Navigator } from "../nav/navigator.svelte";
import History from "../screens/History.svelte";
import { find, render } from "../ui/test/mount";

/** A navigator whose window switches do nothing, on the history. */
const historyNav = () => new Navigator({ reduce: async () => {}, restore: async () => {} }, { name: "history" });

/**
 * The history screen answered by the recorded exchanges `name`, through
 * `wrap` when given; every command sent is kept.
 */
async function screen(name: string, wrap: (send: Send) => Send = (send) => send) {
  const set = await loadExchanges(name);
  if (set === null) throw new Error(`no fixture ${name}`);
  const { send: recorded, clock } = replayed(set);
  const answer = wrap(recorded);
  const sent: Command[] = [];
  const send: Send = (command) => {
    sent.push(command);
    return answer(command);
  };
  const root = render(History, { nav: historyNav(), send, clock });
  await settle();
  return { root, sent, nowMs: set.nowMs };
}

async function settle() {
  for (let i = 0; i < 5; i++) {
    await new Promise((done) => setTimeout(done, 0));
    flushSync();
  }
}

/** Types `text` in the search, as the user does. */
async function type(root: HTMLElement, text: string) {
  const input = find<HTMLInputElement>(root, "input[type=search]");
  input.value = text;
  input.dispatchEvent(new Event("input", { bubbles: true }));
  await settle();
}

afterEach(() => vi.unstubAllGlobals());

describe("History", () => {
  it("lists the conversations by day with their time, and opens the newest", async () => {
    const { root } = await screen("history");
    const days = [...root.querySelectorAll("h2")].map((h) => h.textContent);
    expect(days.slice(0, 2)).toEqual(["Aujourd'hui", "Hier"]);
    const first = find(root, "[data-history-list] button[aria-current]");
    expect(first.textContent).toContain("Cherche les derniers résultats du build");
    expect(first.querySelector(".time")?.textContent).toMatch(/^\d{1,2} h \d{2}$/);
    expect(find(root, "article h1").textContent).toBe(
      "Cherche les derniers résultats du build et résume-moi les erreurs.",
    );
    expect([...root.querySelectorAll(".actions li")].map((li) => li.textContent)).toEqual([
      "Lire l'état du dernier build",
      "Ouvrir logs/test.log",
      "Lancer « npm test », avec ton accord",
    ]);
    expect(find(root, ".meta").textContent).toMatch(/^Aujourd'hui à \d{1,2} h \d{2}, modèle sur cet ordinateur$/);
  });

  it("opens the conversation chosen", async () => {
    const { root, sent } = await screen("history");
    const buttons = [...root.querySelectorAll<HTMLButtonElement>("[data-history-list] button")];
    buttons[1].click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "history.get", sessionId: "demo-session-01" });
    expect(find(root, "article h1").textContent).toBe("Affiche le graphique des ventes à l'écran.");
    expect(buttons[1].getAttribute("aria-current")).toBe("true");
  });

  it("searches what is typed, and says the search covers the first request only", async () => {
    const { root, sent } = await screen("history");
    const input = find<HTMLInputElement>(root, "input[type=search]");
    expect(document.getElementById(input.getAttribute("aria-describedby") ?? "")?.textContent).toBe(
      "Cherche dans le début de la première demande de chaque conversation.",
    );
    await type(root, "build");
    expect(sent.at(-1)).toMatchObject({ type: "history.list", query: "build", after: null });
    const previews = [...root.querySelectorAll("[data-history-list] .preview")].map((p) => p.textContent);
    expect(previews).toHaveLength(4);
    expect(previews.every((p) => p?.toLowerCase().includes("build"))).toBe(true);
  });

  it("asks for a refused next page once, until « Réessayer »", async () => {
    // happy-dom has no layout: the end of the list is always in view, and
    // each observer reports it after `observe`, as a browser does, or again
    // when `scrolled` (the user brings the end back into view).
    const observers = new Set<() => void>();
    const scrolled = () => observers.forEach((report) => report());
    vi.stubGlobal(
      "IntersectionObserver",
      class {
        #report = () => this.callback([{ isIntersecting: true } as IntersectionObserverEntry], this as never);
        constructor(private readonly callback: IntersectionObserverCallback) {}
        observe() {
          observers.add(this.#report);
          queueMicrotask(this.#report);
        }
        disconnect() {
          observers.delete(this.#report);
        }
      },
    );
    const { root, sent } = await screen("history", (recorded) => async (command) =>
      command.type === "history.list" && command.after !== null
        ? { status: "rejected", error: { code: "history_unavailable" } }
        : recorded(command),
    );
    const pages = () => sent.filter((c) => c.type === "history.list" && c.after !== null).length;
    expect(pages()).toBe(1);
    const list = find(root, "[data-history-list]");
    expect(find(list, "[role=alert]").textContent).toContain("Les conversations plus anciennes n'ont pas pu être chargées.");
    scrolled();
    await settle();
    expect(pages()).toBe(1);
    find<HTMLButtonElement>(root, "[data-history-list] [role=alert] button").click();
    await settle();
    expect(pages()).toBe(2);
    await type(root, "");
    expect(pages()).toBe(3);
  });

  it("says when no first request contains the search", async () => {
    const { root } = await screen("history");
    await type(root, "xyz");
    expect(find(root, "[data-history-list] [role=status]").textContent?.trim()).toBe(
      "Aucune première demande ne contient « xyz ».",
    );
  });

  it("says when there is no conversation yet", async () => {
    const { root } = await screen("history_empty");
    expect(find(root, "[data-history-list] [role=status]").textContent?.trim()).toMatch(/^Aucune conversation/);
    expect(root.querySelector("article")).toBeNull();
    expect(root.textContent).not.toContain("Choisis une conversation");
  });

  it("says when the history cannot be read, and tries again on demand", async () => {
    const { root, sent } = await screen("history_unavailable");
    const alert = find(root, "[data-history-list] [role=alert]");
    expect(alert.textContent).toContain("L'historique ne peut pas être lu pour l'instant.");
    const count = sent.filter((c) => c.type === "history.list").length;
    find<HTMLButtonElement>(alert, "button").click();
    await settle();
    expect(sent.filter((c) => c.type === "history.list")).toHaveLength(count + 1);
  });

  it("shows « Reprendre », « Exporter » and « Supprimer » off, with the reason", async () => {
    const { root } = await screen("history");
    const buttons = [...root.querySelectorAll<HTMLButtonElement>("footer button")];
    expect(buttons.map((b) => [b.textContent?.trim(), b.disabled])).toEqual([
      ["Reprendre la conversation", true],
      ["Exporter", true],
      ["Supprimer", true],
    ]);
    const reason = document.getElementById(buttons[0].getAttribute("aria-describedby") ?? "");
    expect(reason?.textContent).toBe("Jarvis ne sait pas encore reprendre, exporter ni supprimer une conversation.");
  });

  it("never renders an answer as HTML", async () => {
    const { root } = await screen("history", () => async (command): Promise<CommandOutcome> => {
      const at = 1_796_634_900_000;
      if (command.type === "history.list") {
        return { status: "sessions", sessions: [{ id: "s", preview: "<b>gras</b>", turnCount: 1, createdAtMs: at, updatedAtMs: at }], next: null };
      }
      if (command.type !== "history.get") return { status: "rejected", error: { code: "unavailable", command: command.type } };
      const turn: Turn = {
        id: "t",
        sessionId: "s",
        input: { source: "text", text: "<b>gras</b>" },
        lang: "fr",
        output: "<img src=x onerror=alert(1)>",
        status: "done",
        toolCalls: [],
        toolResults: [],
        latency: null,
        startedAtMs: at,
        endedAtMs: at,
      };
      return { status: "session", session: { id: "s", profile: "standard", createdAtMs: at, updatedAtMs: at, turns: [turn] } };
    });
    expect(root.querySelector("img")).toBeNull();
    expect(find(root, ".answer").textContent).toBe("<img src=x onerror=alert(1)>");
    expect(find(root, ".meta").textContent).toContain("modèle « standard »");
  });
});
