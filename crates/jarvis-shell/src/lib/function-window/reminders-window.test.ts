// @vitest-environment happy-dom
// The reminders' window, as the plugin builds it (`plugins/reminders/window`):
// mounted on its own page, it lists the reminders from `reminders.list`'s
// result, and lists them again after a change it made.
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

function ended(turnId: string) {
  return { type: "jarvis.event", event: { turnId, event: { type: "turn.ended", status: "done" } } };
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

  it("adds one from its form", () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "jarvis.hello", lang: "fr", theme: {} });
    (document.getElementById("what") as HTMLInputElement).value = "Payer le loyer";
    (document.getElementById("when") as HTMLInputElement).value = "2026-12-20T09:00";
    (document.getElementById("add") as HTMLFormElement).requestSubmit();
    expect(hud.posted[1]).toEqual({
      type: "tool.run",
      requestId: 2,
      tool: "reminders.create",
      arguments: { text: "Payer le loyer", at: "2026-12-20T09:00" },
      label: "Créer le rappel « Payer le loyer »",
    });
  });

  it("says when none is to come, and when the list could not be read", () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "jarvis.hello", lang: "fr", theme: {} });
    hud.hear(started(1, "t1"));
    hud.hear(result("t1", "No reminder."));
    expect(document.getElementById("status")!.textContent).toBe("Aucun rappel à venir.");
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
