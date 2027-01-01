// @vitest-environment happy-dom
// The reminders' window, as the plugin builds it (`plugins/reminders/window`):
// mounted on its own page, it lists the reminders from `reminders.list`'s
// result, adds, moves and marks one done, lists them again whenever Jarvis
// says they changed, and says in the window what could not be done.
import { beforeEach, describe, expect, it, vi } from "vitest";
import page from "../../../../../plugins/reminders/window/index.html?raw";
import { start } from "../../../../../plugins/reminders/window/window.js";
import { parseList } from "../../../../../plugins/reminders/window/reminders.js";

const LIST = [
  "- r1: « Appeler Paul » (once), rings 2026-12-14 09:00 (UTC+01:00), Monday",
  "- r2: « Sortir les poubelles » (every Monday, Thursday), rings 2026-12-15 19:30 (UTC+01:00), Tuesday",
].join("\n");

/** The page's port to the HUD: the calls and cancels it posted, what else it said, and a way to answer it. */
function port() {
  const posted: Record<string, unknown>[] = [];
  const said: Record<string, unknown>[] = [];
  let hear: (data: unknown) => void = () => {};
  return {
    posted,
    said,
    port: {
      post: (message: unknown) => {
        const data = message as Record<string, unknown>;
        (data.type === "call" || data.type === "cancel" ? posted : said).push(data);
      },
      listen: (onmessage: (data: unknown) => void) => (hear = onmessage),
    },
    hear: (data: unknown) => hear(data),
  };
}

/** The HUD's answer to the page's call `id`. */
function answer(id: number, text: string, outcome = "done") {
  return { type: "result", id, outcome, text };
}

/** Lets the page's awaited results run. */
async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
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

function formStatus(): string {
  return document.getElementById("form-status")!.textContent ?? "";
}

function items(): string[] {
  return [...document.querySelectorAll("#list .text")].map((node) => node.textContent ?? "");
}

beforeEach(() => {
  // The body alone: the test imports the page's script, and loads no style.
  document.head.querySelectorAll("style").forEach((sheet) => sheet.remove());
  document.documentElement.removeAttribute("style");
  document.body.innerHTML = /<body>([\s\S]*)<\/body>/.exec(page)![1];
});

describe("the reminders' window", () => {
  it("lists the reminders once the HUD said hello, in the HUD's colours", async () => {
    const hud = port();
    start(document, hud.port, () => new Date(2026, 11, 13, 18, 0));
    expect(hud.posted).toEqual([]);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: { "--color-accent": "#50b4ff" } });
    expect(document.documentElement.style.getPropertyValue("--color-accent")).toBe("#50b4ff");
    expect(hud.posted).toEqual([
      { type: "call", id: 1, tool: "reminders.list", arguments: {}, label: "Lister les rappels" },
    ]);
    hud.hear(answer(1, LIST));
    await settle();
    expect(items()).toEqual(["Appeler Paul", "Sortir les poubelles"]);
    const when = [...document.querySelectorAll("#list .when")].map((node) => node.textContent);
    expect(when[1]).toBe("mardi 15 décembre, 19:30 · chaque lundi, jeudi");
  });

  it("puts the form under the list, and quiet actions under each reminder", async () => {
    const hud = port();
    start(document, hud.port, () => new Date(2026, 11, 13, 18, 0));
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    hud.hear(answer(1, LIST));
    await settle();
    const list = document.getElementById("list")!;
    const add = document.getElementById("add-button")!;
    expect(list.compareDocumentPosition(add) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(document.getElementById("add-title")!.textContent).toBe("Nouveau rappel");
    const kinds = [...list.querySelectorAll("button")].map((button) => button.className);
    expect(kinds).toEqual(Array(6).fill("quiet"));
  });

  it("takes the HUD's colour scheme, sheet and fonts, then says it is ready", () => {
    const hud = port();
    // happy-dom has no fonts: a `FontFace` that keeps its family, and a set that keeps them.
    const added: { family: string }[] = [];
    vi.stubGlobal(
      "FontFace",
      class {
        constructor(readonly family: string) {}
      },
    );
    Object.defineProperty(document, "fonts", { configurable: true, value: { add: (face: { family: string }) => added.push(face) } });
    start(document, hud.port);
    expect(hud.said).toEqual([]);
    const font = { family: "Saira", weight: 400, data: new ArrayBuffer(8) };
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {}, colorScheme: "light", style: "button { color: red; }", fonts: [font] });
    expect(document.documentElement.style.getPropertyValue("color-scheme")).toBe("light");
    const sheets = document.head.querySelectorAll("style");
    expect([...sheets].map((sheet) => sheet.textContent)).toEqual(["button { color: red; }"]);
    expect(added.map((face) => face.family)).toEqual(["Saira"]);
    expect(hud.said).toEqual([{ type: "ready" }]);
    // A change of theme replaces the sheet and the scheme; the fonts stay.
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {}, colorScheme: "dark", style: "button { color: blue; }", fonts: [font] });
    expect(document.documentElement.style.getPropertyValue("color-scheme")).toBe("dark");
    expect([...document.head.querySelectorAll("style")].map((sheet) => sheet.textContent)).toEqual(["button { color: blue; }"]);
    expect(added).toHaveLength(1);
    expect(hud.said).toHaveLength(2);
    vi.unstubAllGlobals();
    Reflect.deleteProperty(document, "fonts");
  });

  it("marks one done, and lists them again when Jarvis says they changed", async () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    hud.hear(answer(1, LIST));
    await settle();
    const done = document.querySelector<HTMLButtonElement>('button[aria-label="Marquer « Appeler Paul » comme fait"]');
    done!.click();
    expect(hud.posted[1]).toEqual({
      type: "call",
      id: 2,
      tool: "reminders.done",
      arguments: { id: "r1" },
      label: "Marquer « Appeler Paul » comme fait",
    });
    // A second press while the first runs sends nothing.
    done!.click();
    expect(hud.posted).toHaveLength(2);
    hud.hear({ type: "changed" });
    hud.hear(answer(2, "Reminder done."));
    await settle();
    expect(hud.posted[2]).toMatchObject({ type: "call", tool: "reminders.list", id: 3 });
    hud.hear(answer(3, LIST.split("\n")[1]));
    await settle();
    expect(items()).toEqual(["Sortir les poubelles"]);
    expect(document.querySelector('button[aria-disabled="true"]')).toBeNull();
  });

  it("lists them again after a change made by voice, once while a reading runs", async () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    hud.hear({ type: "changed" });
    hud.hear({ type: "changed" });
    expect(hud.posted).toHaveLength(1);
    hud.hear(answer(1, LIST));
    await settle();
    expect(hud.posted).toHaveLength(2);
    expect(hud.posted[1]).toMatchObject({ tool: "reminders.list", id: 2 });
    hud.hear(answer(2, LIST.split("\n")[0]));
    await settle();
    expect(items()).toEqual(["Appeler Paul"]);
    expect(hud.posted).toHaveLength(2);
  });

  it("moves one an hour after its next occurrence", async () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    hud.hear(answer(1, LIST));
    await settle();
    document.querySelector<HTMLButtonElement>('button[aria-label="Décaler « Appeler Paul » d\'une heure"]')!.click();
    expect(hud.posted[1]).toMatchObject({ tool: "reminders.update", arguments: { id: "r1", at: "2026-12-14T10:00" } });
  });

  it("adds one with its button, in a frame that drops a form's submit", () => {
    dropSubmits();
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    (document.getElementById("what") as HTMLInputElement).value = "Payer le loyer";
    (document.getElementById("when") as HTMLInputElement).value = "2026-12-20T09:00";
    document.getElementById("add-button")!.click();
    expect(hud.posted[1]).toEqual({
      type: "call",
      id: 2,
      tool: "reminders.create",
      arguments: { text: "Payer le loyer", at: "2026-12-20T09:00" },
      label: "Créer le rappel « Payer le loyer »",
    });
    expect((document.getElementById("what") as HTMLInputElement).value).toBe("");
  });

  it("adds one on Enter in a field", () => {
    dropSubmits();
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    const what = document.getElementById("what") as HTMLInputElement;
    what.value = "Payer le loyer";
    (document.getElementById("when") as HTMLInputElement).value = "2026-12-20T09:00";
    what.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    expect(hud.posted[1]).toMatchObject({ tool: "reminders.create", arguments: { text: "Payer le loyer" } });
  });

  it("asks for the reminder and its time to add one", () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    (document.getElementById("what") as HTMLInputElement).value = "Payer le loyer";
    document.getElementById("add-button")!.click();
    expect(hud.posted).toHaveLength(1);
    expect(formStatus()).toBe("Écris le rappel et choisis quand.");
  });

  it("says beside the form that a reminder could not be added", async () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    hud.hear(answer(1, LIST));
    await settle();
    (document.getElementById("what") as HTMLInputElement).value = "Payer le loyer";
    (document.getElementById("when") as HTMLInputElement).value = "2026-12-20T09:00";
    document.getElementById("add-button")!.click();
    hud.hear(answer(2, "", "refused"));
    await settle();
    expect(formStatus()).toBe("Jarvis n'a pas pu faire ce changement.");
    expect(status()).toBe("");
  });

  it("says a change failed, still after the list is read again, and lets the next one run", async () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    hud.hear(answer(1, LIST));
    await settle();
    document.querySelector<HTMLButtonElement>('button[aria-label="Marquer « Appeler Paul » comme fait"]')!.click();
    hud.hear(answer(2, "unknown reminder", "failed"));
    await settle();
    expect(status()).toBe("Jarvis n'a pas pu faire ce changement.");
    hud.hear({ type: "changed" });
    hud.hear(answer(3, LIST));
    await settle();
    expect(status()).toBe("Jarvis n'a pas pu faire ce changement.");
    document.querySelector<HTMLButtonElement>('button[aria-label="Marquer « Appeler Paul » comme fait"]')!.click();
    expect(hud.posted[3]).toMatchObject({ tool: "reminders.done", id: 4 });
    expect(status()).toBe("");
  });

  it("says a refused change, and says nothing of one cancelled", async () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    hud.hear(answer(1, LIST));
    await settle();
    document.querySelector<HTMLButtonElement>('button[aria-label="Décaler « Appeler Paul » à demain"]')!.click();
    hud.hear(answer(2, "", "cancelled"));
    await settle();
    expect(status()).toBe("");
    expect(document.querySelector('button[aria-disabled="true"]')).toBeNull();
    document.querySelector<HTMLButtonElement>('button[aria-label="Décaler « Appeler Paul » à demain"]')!.click();
    hud.hear(answer(3, "", "refused"));
    await settle();
    expect(status()).toBe("Jarvis n'a pas pu faire ce changement.");
  });

  it("says the list could not be read", async () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    hud.hear(answer(1, "", "failed"));
    await settle();
    expect(status()).toBe("Jarvis n'a pas pu lire tes rappels.");
  });

  it("says when none is to come, and greets once", async () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    hud.hear(answer(1, "No reminder."));
    await settle();
    expect(status()).toBe("Aucun rappel à venir.");
    hud.hear(answer(99, "- x: « y » (once), already rung"));
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    expect(hud.posted).toHaveLength(1);
  });
});

describe("parseList", () => {
  it("reads a postponed and a rung reminder, a text with brackets kept whole", () => {
    const [postponed, rung] = parseList(
      "- a: « Voir (et appeler) Léa » (every day), postponed to 2026-12-14 09:10 (UTC+01:00)\n" +
        "- b: « Pain » (once), already rung\nNo reminder.",
    );
    expect(postponed).toMatchObject({ id: "a", text: "Voir (et appeler) Léa", kind: "postponed", at: { h: 9, min: 10 } });
    expect(rung).toMatchObject({ id: "b", kind: "rung", at: null });
  });

  // The plugin writes the day before the date (JAR-649).
  it.each([
    ["rings today, 2026-12-14 09:10 (UTC+01:00), Monday", "due"],
    ["rings tomorrow, 2026-12-14 09:10 (UTC+01:00), Monday", "due"],
    ["postponed to today, 2026-12-14 09:10 (UTC+01:00), Monday", "postponed"],
  ])("reads the date after its day: %s", (next, kind) => {
    const [reminder] = parseList(`- a: « Pain » (once), ${next}`);
    expect(reminder).toMatchObject({ kind, at: { y: 2026, m: 12, d: 14, h: 9, min: 10 } });
  });
});
