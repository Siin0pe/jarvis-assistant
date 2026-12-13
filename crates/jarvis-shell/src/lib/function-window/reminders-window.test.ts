// @vitest-environment happy-dom
// The reminders' window, as the plugin builds it (`plugins/reminders/window`):
// mounted on its own page, it lists the reminders from `reminders.list`'s
// result, adds, moves and marks one done, lists them again after a change
// it made, and says in the window what could not be done.
import { beforeEach, describe, expect, it } from "vitest";
import page from "../../../../../plugins/reminders/window/index.html?raw";
import { start } from "../../../../../plugins/reminders/window/window.js";
import { parseList } from "../../../../../plugins/reminders/window/reminders.js";

const LIST = [
  "- r1: « Appeler Paul » (once), next 2026-12-14 09:00 (UTC+01:00)",
  "- r2: « Sortir les poubelles » (every Monday, Thursday), next 2026-12-15 19:30 (UTC+01:00)",
].join("\n");

/** The page's port to the HUD: what it posted, and a way to answer it. */
function port() {
  const posted: Record<string, unknown>[] = [];
  let hear: (data: unknown) => void = () => {};
  return {
    posted,
    port: {
      post: (message: unknown) => posted.push(message as Record<string, unknown>),
      listen: (onmessage: (data: unknown) => void) => (hear = onmessage),
    },
    hear: (data: unknown) => hear(data),
  };
}

function result(turnId: string, text: string, tool = "c1") {
  return {
    type: "jarvis.event",
    event: { turnId, event: { type: "tool.result", result: { callId: tool, content: [{ type: "text", text }], outcome: "done", undo: null }, durationMs: null } },
  };
}

function failed(turnId: string, text: string) {
  return {
    type: "jarvis.event",
    event: { turnId, event: { type: "tool.result", result: { callId: "c1", content: [{ type: "text", text }], outcome: "failed", undo: null }, durationMs: null } },
  };
}

function ended(turnId: string, status = "done") {
  return { type: "jarvis.event", event: { turnId, event: { type: "turn.ended", status } } };
}

function status(): string {
  return document.getElementById("status")!.textContent ?? "";
}

/** What the sandboxed frame does with a form: its submit never reaches a script. */
function dropSubmits(): void {
  document.addEventListener(
    "submit",
    (event) => {
      event.preventDefault();
      event.stopImmediatePropagation();
    },
    { capture: true },
  );
}

function started(requestId: unknown, turnId: string) {
  return { type: "jarvis.outcome", requestId, outcome: { status: "turn_started", turnId } };
}

function items(): string[] {
  return [...document.querySelectorAll("#list .text")].map((node) => node.textContent ?? "");
}

beforeEach(() => {
  // The body alone: the test imports the page's script, and loads no style.
  document.body.innerHTML = /<body>([\s\S]*)<\/body>/.exec(page)![1];
});

describe("the reminders' window", () => {
  it("lists the reminders once the HUD said hello, in the HUD's colours", () => {
    const hud = port();
    start(document, hud.port, () => new Date(2026, 11, 13, 18, 0));
    expect(hud.posted).toEqual([]);
    hud.hear({ type: "jarvis.hello", lang: "fr", theme: { "--color-accent": "#50b4ff" } });
    expect(document.documentElement.style.getPropertyValue("--color-accent")).toBe("#50b4ff");
    expect(hud.posted).toEqual([
      { type: "tool.run", requestId: 1, tool: "reminders.list", arguments: {}, label: "Lister les rappels" },
    ]);
    hud.hear(started(1, "t1"));
    hud.hear(result("t1", LIST));
    expect(items()).toEqual(["Appeler Paul", "Sortir les poubelles"]);
    const when = [...document.querySelectorAll("#list .when")].map((node) => node.textContent);
    expect(when[1]).toBe("mardi 15 décembre, 19:30 · chaque lundi, jeudi");
  });

  it("marks one done, then lists them again when its turn ended", () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "jarvis.hello", lang: "fr", theme: {} });
    hud.hear(started(1, "t1"));
    hud.hear(result("t1", LIST));
    const done = document.querySelector<HTMLButtonElement>('button[aria-label="Marquer « Appeler Paul » comme fait"]');
    done!.click();
    expect(hud.posted[1]).toEqual({
      type: "tool.run",
      requestId: 2,
      tool: "reminders.done",
      arguments: { id: "r1" },
      label: "Marquer « Appeler Paul » comme fait",
    });
    // A second press while the first runs sends nothing.
    done!.click();
    expect(hud.posted).toHaveLength(2);
    hud.hear(started(2, "t2"));
    hud.hear(result("t2", "Reminder done."));
    hud.hear(ended("t2"));
    expect(hud.posted[2]).toMatchObject({ tool: "reminders.list", requestId: 3 });
    hud.hear(started(3, "t3"));
    hud.hear(result("t3", LIST.split("\n")[1]));
    expect(items()).toEqual(["Sortir les poubelles"]);
  });

  it("moves one an hour after its next occurrence", () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "jarvis.hello", lang: "fr", theme: {} });
    hud.hear(started(1, "t1"));
    hud.hear(result("t1", LIST));
    document.querySelector<HTMLButtonElement>('button[aria-label="Décaler « Appeler Paul » d\'une heure"]')!.click();
    expect(hud.posted[1]).toMatchObject({ tool: "reminders.update", arguments: { id: "r1", at: "2026-12-14T10:00" } });
  });

  it("adds one with its button, in a frame that drops a form's submit", () => {
    dropSubmits();
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "jarvis.hello", lang: "fr", theme: {} });
    (document.getElementById("what") as HTMLInputElement).value = "Payer le loyer";
    (document.getElementById("when") as HTMLInputElement).value = "2026-12-20T09:00";
    document.getElementById("add-button")!.click();
    expect(hud.posted[1]).toEqual({
      type: "tool.run",
      requestId: 2,
      tool: "reminders.create",
      arguments: { text: "Payer le loyer", at: "2026-12-20T09:00" },
      label: "Créer le rappel « Payer le loyer »",
    });
    expect((document.getElementById("what") as HTMLInputElement).value).toBe("");
    hud.hear(started(2, "t2"));
    hud.hear(result("t2", "Reminder created."));
    hud.hear(ended("t2"));
    expect(hud.posted[2]).toMatchObject({ tool: "reminders.list", requestId: 3 });
  });

  it("adds one on Enter in a field", () => {
    dropSubmits();
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "jarvis.hello", lang: "fr", theme: {} });
    const what = document.getElementById("what") as HTMLInputElement;
    what.value = "Payer le loyer";
    (document.getElementById("when") as HTMLInputElement).value = "2026-12-20T09:00";
    what.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    expect(hud.posted[1]).toMatchObject({ tool: "reminders.create", arguments: { text: "Payer le loyer" } });
  });

  it("asks for the reminder and its time to add one", () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "jarvis.hello", lang: "fr", theme: {} });
    (document.getElementById("what") as HTMLInputElement).value = "Payer le loyer";
    document.getElementById("add-button")!.click();
    expect(hud.posted).toHaveLength(1);
    expect(status()).toBe("Écris le rappel et choisis quand.");
  });

  it("says a change failed, still after the list is read again, and lets the next one run", () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "jarvis.hello", lang: "fr", theme: {} });
    hud.hear(started(1, "t1"));
    hud.hear(result("t1", LIST));
    hud.hear(ended("t1"));
    const done = document.querySelector<HTMLButtonElement>('button[aria-label="Marquer « Appeler Paul » comme fait"]')!;
    done.click();
    hud.hear(started(2, "t2"));
    hud.hear(failed("t2", "unknown reminder"));
    hud.hear(ended("t2"));
    expect(status()).toBe("Jarvis n'a pas pu faire ce changement.");
    hud.hear(started(3, "t3"));
    hud.hear(result("t3", LIST));
    hud.hear(ended("t3"));
    expect(status()).toBe("Jarvis n'a pas pu faire ce changement.");
    document.querySelector<HTMLButtonElement>('button[aria-label="Marquer « Appeler Paul » comme fait"]')!.click();
    expect(hud.posted[3]).toMatchObject({ tool: "reminders.done", requestId: 4 });
    expect(status()).toBe("");
  });

  it("says a change failed when its turn ended without a call", () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "jarvis.hello", lang: "fr", theme: {} });
    hud.hear(started(1, "t1"));
    hud.hear(result("t1", LIST));
    hud.hear(ended("t1"));
    document.querySelector<HTMLButtonElement>('button[aria-label="Décaler « Appeler Paul » à demain"]')!.click();
    hud.hear(started(2, "t2"));
    hud.hear(ended("t2", "failed"));
    expect(status()).toBe("Jarvis n'a pas pu faire ce changement.");
    expect(document.querySelector('button[aria-disabled="true"]')).toBeNull();
  });

  it("says the list could not be read when its turn ended without it", () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "jarvis.hello", lang: "fr", theme: {} });
    hud.hear(started(1, "t1"));
    hud.hear(ended("t1", "failed"));
    expect(status()).toBe("Jarvis n'a pas pu lire tes rappels.");
  });

  it("says when none is to come, and when the list could not be read", () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "jarvis.hello", lang: "fr", theme: {} });
    hud.hear(started(1, "t1"));
    hud.hear(result("t1", "No reminder."));
    expect(status()).toBe("Aucun rappel à venir.");
    hud.hear({ type: "jarvis.outcome", requestId: 99, outcome: null });
    hud.hear({ type: "jarvis.hello", lang: "fr", theme: {} });
    expect(hud.posted).toHaveLength(1);
  });
});

describe("parseList", () => {
  it("reads a postponed and a rung reminder, a text with brackets kept whole", () => {
    const [postponed, rung] = parseList(
      "- a: « Voir (et appeler) Léa » (every day), next postponed to 2026-12-14 09:10 (UTC+01:00)\n" +
        "- b: « Pain » (once), next already rung\nNo reminder.",
    );
    expect(postponed).toMatchObject({ id: "a", text: "Voir (et appeler) Léa", kind: "postponed", at: { h: 9, min: 10 } });
    expect(rung).toMatchObject({ id: "b", kind: "rung", at: null });
  });
});
