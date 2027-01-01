// @vitest-environment happy-dom
// The history screen against the demo's recorded history: the days, the
// first conversation open, the search and its scope, the empty and
// unreadable states, and what is done to a conversation: resumed, deleted
// after a second press.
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
const historyNav = () => new Navigator({ reduce: async () => {}, restore: async () => {}, reduced: async () => false }, { name: "history" });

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
  const nav = historyNav();
  const root = render(History, { nav, send, clock });
  await settle();
  return { root, sent, nav, nowMs: set.nowMs };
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
      "✓ Fait : Lancer « npm test », avec ton accord",
    ]);
    expect(find(root, ".meta").textContent).toMatch(/^Aujourd'hui à \d{1,2} h \d{2}$/);
  });

  /** The history whose open conversation has `change` made to its turns. */
  const withTurns = (change: (turns: Turn[]) => Turn[]) =>
    screen("history", (recorded) => async (command) => {
      const outcome = await recorded(command);
      if (outcome.status !== "session") return outcome;
      return { ...outcome, session: { ...outcome.session, turns: change(outcome.session.turns) } };
    });
  const at = (day: number, hour: number, minute: number) => new Date(2026, 11, day, hour, minute).getTime();

  it("gives each message its time, and names no day in a conversation of one day", async () => {
    const { root } = await withTurns(([turn]) => [{ ...turn, startedAtMs: at(7, 9, 5), endedAtMs: at(7, 9, 7) }]);
    expect(find(root, "article .asked time").textContent).toBe("9 h 05");
    expect(find(root, "article .answered time").textContent).toBe("9 h 07");
    expect(root.querySelectorAll("article h2")).toHaveLength(0);
  });

  it("names each day of a conversation taken up again later", async () => {
    const { root } = await withTurns(([turn]) => [
      { ...turn, id: "a", startedAtMs: at(5, 23, 50), endedAtMs: at(5, 23, 51) },
      { ...turn, id: "b", startedAtMs: at(7, 8, 0), endedAtMs: at(7, 8, 1) },
      { ...turn, id: "c", startedAtMs: at(7, 8, 2), endedAtMs: at(7, 8, 3) },
    ]);
    expect([...root.querySelectorAll("article h2")].map((h) => h.textContent)).toEqual([
      "Samedi 5 décembre",
      "Aujourd'hui",
    ]);
    expect(root.querySelectorAll("article .turn")).toHaveLength(3);
  });

  it("gives no time to an answer whose end was not recorded", async () => {
    const { root } = await withTurns(([turn]) => [{ ...turn, status: "interrupted", endedAtMs: null }]);
    expect(find(root, "article .answer").textContent).not.toBe("");
    expect(root.querySelectorAll("article time")).toHaveLength(1);
    expect(find(root, "article .end").textContent).not.toBe("");
  });

  it("shows the files sent with a request between its text and its time", async () => {
    const attachments = ["C:\\Users\\me\\Documents\\cours.pdf"];
    const { root } = await withTurns(([turn]) => [
      { ...turn, input: { source: "text", text: "Résume ce cours.", attachments } },
    ]);
    const chips = find(root, "article .request + .files");
    expect(chips.textContent).toContain("cours.pdf");
    expect(chips.nextElementSibling?.tagName).toBe("TIME");
  });

  it("names a conversation opened by files alone after them", async () => {
    const attachments = ["/home/me/cours.pdf", "/home/me/fiche.txt"];
    const { root } = await withTurns(([turn]) => [{ ...turn, input: { source: "text", text: "", attachments } }]);
    expect(find(root, "article h1").textContent).toBe("cours.pdf, fiche.txt");
    expect(root.querySelector("article .request")).toBeNull();
    expect(find(root, "article .files").textContent).toContain("fiche.txt");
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

  /** Presses `key` on `target`; `false` when the press was cancelled. */
  const press = (target: HTMLElement, key: string) =>
    target.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));

  it("leaves Home, End and the arrows to the search field", async () => {
    const { root } = await screen("history");
    const input = find<HTMLInputElement>(root, "input[type=search]");
    input.focus();
    for (const key of ["Home", "End", "ArrowUp", "ArrowDown"]) {
      expect(press(input, key), key).toBe(true);
      expect(document.activeElement, key).toBe(input);
    }
  });

  it("moves between the menu's buttons with the arrows", async () => {
    const { root } = await screen("history");
    const [first, second] = root.querySelectorAll<HTMLButtonElement>("nav button");
    first.focus();
    expect(press(first, "ArrowDown")).toBe(false);
    expect(document.activeElement).toBe(second);
    expect(press(second, "ArrowUp")).toBe(false);
    expect(document.activeElement).toBe(first);
  });

  it("searches what is typed, and says the search covers the first request only", async () => {
    const { root, sent } = await screen("history");
    const input = find<HTMLInputElement>(root, "input[type=search]");
    expect(input.placeholder).toBe("Chercher dans l'historique");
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
    expect(find(list, "[role=alert]").textContent).toContain("Jarvis n'a pas pu charger les conversations plus anciennes.");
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

  it("says there is no conversation yet in place of the search and the list", async () => {
    const { root } = await screen("history_empty");
    expect(find(root, "main h1").textContent).toBe("Historique");
    expect(find(root, "main [role=status]").textContent?.trim()).toBe("Aucune conversation pour l'instant.");
    expect(root.querySelector("input[type=search]")).toBeNull();
    expect(root.querySelector("[data-history-list]")).toBeNull();
    expect(document.activeElement).toBe(find(root, "main h1"));
    expect(root.querySelector("article")).toBeNull();
  });

  it("says when the history cannot be read, and tries again on demand", async () => {
    const { root, sent } = await screen("history_unavailable");
    const alert = find(root, "main [role=alert]");
    expect(alert.textContent?.trim()).toBe("Jarvis ne peut pas lire l'historique pour l'instant.");
    expect(root.querySelector("input[type=search]")).toBeNull();
    const count = sent.filter((c) => c.type === "history.list").length;
    find<HTMLButtonElement>(root, "main .retry").click();
    await settle();
    expect(sent.filter((c) => c.type === "history.list")).toHaveLength(count + 1);
  });

  it("opens the newest conversation once « Réessayer » reads the history", async () => {
    let refused = false;
    const { root } = await screen("history", (recorded) => async (command) => {
      if (command.type === "history.list" && !refused) {
        refused = true;
        return { status: "rejected", error: { code: "history_unavailable" } };
      }
      return await recorded(command);
    });
    find<HTMLButtonElement>(root, "main .retry").click();
    await settle();
    expect(find(root, "article h1").textContent).toContain("Cherche les derniers résultats du build");
    expect(root.querySelector("input[type=search]")).not.toBeNull();
  });

  it("says there is no conversation left once the last one is deleted", async () => {
    const { root } = await screen("history", (recorded) => async (command) => {
      const outcome = await recorded(command);
      return outcome.status === "sessions" ? { ...outcome, sessions: outcome.sessions.slice(0, 1), next: null } : outcome;
    });
    await deleteOpen(root);
    expect(find(root, "main [role=status]").textContent?.trim()).toBe("Aucune conversation pour l'instant.");
    expect(root.querySelector("footer")).toBeNull();
    expect(document.activeElement).toBe(find(root, ".detail"));
  });

  /** The buttons under the open conversation, by their text. */
  function button(root: HTMLElement, text: string): HTMLButtonElement {
    const found = [...root.querySelectorAll<HTMLButtonElement>("footer button")].find(
      (b) => b.textContent?.trim() === text,
    );
    if (found === undefined) throw new Error(`no button ${text}`);
    return found;
  }

  /** The conversation open, by its id in the list. */
  const openId = (root: HTMLElement) =>
    find(root, "[data-history-list] button[aria-current]").closest("li")?.dataset.sessionId;

  it("resumes the open conversation and shows the full screen", async () => {
    const { root, sent, nav } = await screen("history");
    const open = sent.find((c) => c.type === "history.get");
    button(root, "Reprendre la conversation").click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "history.resume", sessionId: open?.type === "history.get" && open.sessionId });
    expect(nav.screen).toEqual({ name: "fullscreen" });
  });

  it("stays on the history and says why when the core refuses to resume", async () => {
    const { root, nav } = await screen("history", (send) => async (command) =>
      command.type === "history.resume"
        ? { status: "rejected", error: { code: "history_unavailable" } }
        : await send(command),
    );
    button(root, "Reprendre la conversation").click();
    await settle();
    expect(nav.screen).toEqual({ name: "history" });
    expect(find(root, "footer [role=alert]").textContent).toBe("L'historique ne peut pas être modifié pour l'instant.");
  });

  it("offers « Reprendre » and « Supprimer » under the conversation", async () => {
    const { root } = await screen("history");
    const labels = [...root.querySelectorAll<HTMLButtonElement>("footer button")].map((b) => b.textContent?.trim());
    expect(labels).toEqual(["Reprendre la conversation", "Supprimer"]);
    expect(button(root, "Reprendre la conversation").disabled).toBe(false);
    expect(button(root, "Supprimer").disabled).toBe(false);
  });

  it("asks before deleting, and « Annuler » keeps the conversation", async () => {
    const { root, sent } = await screen("history");
    button(root, "Supprimer").click();
    await settle();
    expect(find(root, "footer [role=group] p").textContent).toBe(
      "Supprimer cette conversation et ses 2 échanges ? C'est irréversible.",
    );
    expect(document.activeElement?.textContent?.trim()).toBe("Annuler");
    button(root, "Annuler").click();
    await settle();
    expect(sent.some((c) => c.type === "history.delete")).toBe(false);
    expect(document.activeElement?.textContent?.trim()).toBe("Supprimer");
  });

  it("marks the delete confirmation pending with aria-disabled, and sends once while a delete is on its way", async () => {
    let answer: (outcome: CommandOutcome) => void = () => {};
    const { root, sent } = await screen("history", (send) => async (command) =>
      command.type === "history.delete"
        ? await new Promise<CommandOutcome>((done) => (answer = done))
        : await send(command),
    );
    button(root, "Supprimer").click();
    await settle();
    button(root, "Supprimer définitivement").click();
    flushSync();
    const confirm = button(root, "Supprimer définitivement");
    const cancel = button(root, "Annuler");
    for (const one of [confirm, cancel]) {
      expect(one.getAttribute("aria-disabled")).toBe("true");
      expect(one.hasAttribute("disabled")).toBe(false);
    }
    confirm.click();
    flushSync();
    cancel.click();
    flushSync();
    expect(sent.filter((c) => c.type === "history.delete")).toHaveLength(1);
    expect(root.querySelector("footer [role=group]")).not.toBeNull();
    answer({ status: "accepted" });
    await settle();
    expect(sent.filter((c) => c.type === "history.delete")).toHaveLength(1);
  });

  it("marks resume and delete pending with aria-disabled, and sends once while a resume is on its way", async () => {
    let answer: (outcome: CommandOutcome) => void = () => {};
    const { root, sent } = await screen("history", (send) => async (command) =>
      command.type === "history.resume"
        ? await new Promise<CommandOutcome>((done) => (answer = done))
        : await send(command),
    );
    const resume = button(root, "Reprendre la conversation");
    const remove = button(root, "Supprimer");
    resume.click();
    flushSync();
    for (const one of [resume, remove]) {
      expect(one.getAttribute("aria-disabled")).toBe("true");
      expect(one.hasAttribute("disabled")).toBe(false);
    }
    resume.click();
    remove.click();
    flushSync();
    expect(sent.filter((c) => c.type === "history.resume")).toHaveLength(1);
    expect(root.querySelector("footer [role=group]")).toBeNull();
    answer({ status: "accepted" });
    await settle();
    expect(sent.filter((c) => c.type === "history.resume")).toHaveLength(1);
  });

  it("deletes once confirmed, and opens the next conversation", async () => {
    const { root, sent } = await screen("history");
    const rows = () => root.querySelectorAll("[data-history-list] li[data-session-id]").length;
    const before = rows();
    const deleted = openId(root);
    button(root, "Supprimer").click();
    await settle();
    button(root, "Supprimer définitivement").click();
    await settle();
    expect(sent.filter((c) => c.type === "history.delete")).toEqual([{ type: "history.delete", sessionId: deleted }]);
    expect(rows()).toBe(before - 1);
    expect(root.querySelector(`[data-session-id="${deleted}"]`)).toBeNull();
    expect(openId(root)).not.toBe(deleted);
    expect(sent.at(-1)?.type).toBe("history.get");
  });

  /** Deletes the open conversation, as the user does: « Supprimer », then the confirmation. */
  async function deleteOpen(root: HTMLElement) {
    button(root, "Supprimer").click();
    await settle();
    button(root, "Supprimer définitivement").click();
    await settle();
  }

  it("keeps the conversation and says why when the core cannot delete it", async () => {
    const { root } = await screen("history", (send) => async (command) =>
      command.type === "history.delete"
        ? { status: "rejected", error: { code: "history_unavailable" } }
        : await send(command),
    );
    const kept = openId(root);
    await deleteOpen(root);
    expect(openId(root)).toBe(kept);
    expect(find(root, "footer [role=alert]").textContent).toBe("L'historique ne peut pas être modifié pour l'instant.");
    expect(document.activeElement?.textContent?.trim()).toBe("Supprimer");
  });

  it("drops a conversation the core no longer has, as a deleted one", async () => {
    const { root } = await screen("history", (send) => async (command) =>
      command.type === "history.delete"
        ? { status: "rejected", error: { code: "unknown_session", sessionId: command.sessionId } }
        : await send(command),
    );
    const gone = openId(root);
    await deleteOpen(root);
    expect(root.querySelector(`[data-session-id="${gone}"]`)).toBeNull();
    expect(openId(root)).not.toBe(gone);
    expect(root.querySelector("footer [role=alert]")).toBeNull();
  });

  it("gives the focus to the column once deleted", async () => {
    const { root } = await screen("history");
    await deleteOpen(root);
    expect(document.activeElement).toBe(find(root, ".detail"));
  });

  it("keeps the conversation chosen while a delete was on its way", async () => {
    let answer: (outcome: CommandOutcome) => void = () => {};
    const { root } = await screen("history", (send) => async (command) =>
      command.type === "history.delete"
        ? await new Promise<CommandOutcome>((done) => (answer = done))
        : await send(command),
    );
    button(root, "Supprimer").click();
    await settle();
    button(root, "Supprimer définitivement").click();
    await settle();
    const rows = [...root.querySelectorAll<HTMLElement>("[data-history-list] li[data-session-id]")];
    const chosen = rows[3].dataset.sessionId;
    find<HTMLButtonElement>(rows[3], "button").click();
    await settle();
    answer({ status: "accepted" });
    await settle();
    expect(openId(root)).toBe(chosen);
  });

  it("opens the first one listed when the deleted one was not in the list", async () => {
    const { root, sent } = await screen("history");
    const rows = () => [...root.querySelectorAll<HTMLElement>("[data-history-list] li[data-session-id]")];
    // « Affiche le graphique des ventes », which « build » does not find.
    const sales = rows()[1];
    const deleted = sales.dataset.sessionId;
    find<HTMLButtonElement>(sales, "button").click();
    await settle();
    await type(root, "build");
    expect(rows().map((li) => li.dataset.sessionId)).not.toContain(deleted);
    await deleteOpen(root);
    const first = rows()[0].dataset.sessionId;
    expect(sent.at(-1)).toEqual({ type: "history.get", sessionId: first });
    expect(openId(root)).toBe(first);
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
        output: "**Voici** <img src=x onerror=alert(1)>",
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
    // The Markdown marks hidden as in the full screen (JAR-317), the HTML as text.
    expect(find(root, ".answer").textContent).toBe("Voici <img src=x onerror=alert(1)>");
  });
});
