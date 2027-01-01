// @vitest-environment happy-dom
// The notes' window, as the plugin builds it (`plugins/notes/window`):
// mounted on its own page, it lists the notes from `notes.list`'s result,
// searches them, adds one, changes one read whole by `notes.read`, removes
// one after a second press, and lists them again whenever Jarvis says they
// changed, keeping the search, the text being written and the focus. Every
// action is a button or a field of the page, pressed as the keyboard does.
import { beforeEach, describe, expect, it } from "vitest";
import page from "../../../../../plugins/notes/window/index.html?raw";
import { parseList, parseNote, short } from "../../../../../plugins/notes/window/notes.js";
import { start } from "../../../../../plugins/notes/window/window.js";
import kit from "./kit.css?raw";

/** `notes.list`'s text, as the plugin writes it. */
const LIST = [
  "3 notes, the newest first:",
  "- n3: « Le code du local est 4821 » (2026-12-24)",
  "- n2: « Idée cadeau : un livre » (2026-12-20)",
  "- n1: « Pointure de Sam : 38 » (2026-12-01)",
].join("\n");

/** `LIST` without the note `id`. */
function without(id: string): string {
  return LIST.split("\n")
    .filter((line) => !line.startsWith(`- ${id}:`))
    .join("\n");
}

/** The page's port to the HUD: the calls it posted, and a way to answer it. */
function port() {
  const posted: Record<string, unknown>[] = [];
  let hear: (data: unknown) => void = () => {};
  return {
    posted,
    port: {
      post: (message: unknown) => {
        const data = message as Record<string, unknown>;
        if (data.type === "call") posted.push(data);
      },
      listen: (onmessage: (data: unknown) => void) => (hear = onmessage),
    },
    hear: (data: unknown) => hear(data),
  };
}

function answer(id: number, text: string, outcome = "done") {
  return { type: "result", id, outcome, text };
}

async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
}

function element<T extends HTMLElement = HTMLElement>(id: string): T {
  return document.getElementById(id) as T;
}

function body(): HTMLTextAreaElement {
  return element<HTMLTextAreaElement>("body");
}

function status(): string {
  return element("status").textContent ?? "";
}

function texts(): string[] {
  return [...document.querySelectorAll("#list .text")].map((node) => node.textContent ?? "");
}

function find(label: string): HTMLButtonElement {
  // Compared, not put in a selector: the English labels hold double quotes.
  const button = [...document.querySelectorAll("button")].find((b) => b.getAttribute("aria-label") === label);
  if (button === undefined) throw new Error(`no button ${label}`);
  return button;
}

/** A press from the keyboard: the button focused, then clicked, as Enter does. */
function press(label: string): void {
  const button = find(label);
  button.focus();
  button.click();
}

function focused(): string | null {
  return document.activeElement?.getAttribute("aria-label") ?? document.activeElement?.id ?? null;
}

function type(search: string): void {
  const field = element<HTMLInputElement>("search");
  field.value = search;
  field.dispatchEvent(new Event("input"));
}

/** The window greeted and showing `LIST`. */
async function listed() {
  const hud = port();
  start(document, hud.port);
  hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
  hud.hear(answer(1, LIST));
  await settle();
  return hud;
}

beforeEach(() => {
  document.head.querySelectorAll("style").forEach((sheet) => sheet.remove());
  document.documentElement.removeAttribute("style");
  document.body.innerHTML = /<body>([\s\S]*)<\/body>/.exec(page)![1];
});

describe("the notes' window", () => {
  it("lists the notes once the HUD said hello, each with its day", async () => {
    const hud = port();
    start(document, hud.port);
    expect(hud.posted).toEqual([]);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    expect(status()).toBe("Lecture des notes…");
    expect(hud.posted).toEqual([{ type: "call", id: 1, tool: "notes.list", arguments: {}, label: "Lister les notes" }]);
    hud.hear(answer(1, LIST));
    await settle();
    expect(texts()).toEqual(["Le code du local est 4821", "Idée cadeau : un livre", "Pointure de Sam : 38"]);
    expect(document.querySelector("#list .date")!.textContent).toBe("24 décembre 2026");
    expect(status()).toBe("");
    expect(element("more").hidden).toBe(true);
  });

  it("can be walked with Tab: the editor, the search, then each note's buttons, all named", async () => {
    await listed();
    const stops = [...document.querySelectorAll<HTMLElement>("textarea, input, button:not([hidden])")];
    expect(stops.map((stop) => stop.getAttribute("aria-label") ?? stop.id).slice(0, 5)).toEqual([
      "body",
      "save",
      "search",
      "Modifier la note « Le code du local est 4821 »",
      "Effacer la note « Le code du local est 4821 »",
    ]);
    const kinds = [...document.querySelectorAll("#list button")].map((button) => button.className);
    expect(new Set(kinds)).toEqual(new Set(["quiet"]));
    // The page sets no order of its own: Tab follows the page.
    expect(document.querySelector("[tabindex]")).toBeNull();
  });

  it("searches as the user types, one reading at a time, the last words last", async () => {
    const hud = await listed();
    type("co");
    type("code");
    expect(hud.posted).toHaveLength(2);
    expect(hud.posted[1]).toEqual({
      type: "call",
      id: 2,
      tool: "notes.list",
      arguments: { query: "co" },
      label: "Chercher dans les notes",
    });
    hud.hear(answer(2, LIST));
    await settle();
    expect(hud.posted[2]).toMatchObject({ arguments: { query: "code" } });
    hud.hear(answer(3, "No note holds the text of the query."));
    await settle();
    expect(texts()).toEqual([]);
    expect(status()).toBe("Aucune note ne contient ce texte.");
  });

  it("adds one with Ctrl + Enter, not with Enter alone, then empties the editor", async () => {
    const hud = await listed();
    body().value = "Rendre la clé\nau voisin";
    body().dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    expect(hud.posted).toHaveLength(1);
    body().dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", ctrlKey: true, bubbles: true }));
    expect(hud.posted[1]).toEqual({
      type: "call",
      id: 2,
      tool: "notes.add",
      arguments: { text: "Rendre la clé\nau voisin" },
      label: "Noter « Rendre la clé au voisin »",
    });
    hud.hear(answer(2, "Note kept."));
    await settle();
    expect(body().value).toBe("");
  });

  it("asks for a text to add one", async () => {
    const hud = await listed();
    body().value = "  ";
    element("save").click();
    expect(hud.posted).toHaveLength(1);
    expect(status()).toBe("Écris le texte de la note.");
  });

  it("changes one from its whole text, then gives back what was being added", async () => {
    const hud = await listed();
    body().value = "brouillon";
    press("Modifier la note « Le code du local est 4821 »");
    expect(hud.posted[1]).toMatchObject({ tool: "notes.read", arguments: { id: "n3" }, label: "Lire une note" });
    hud.hear(answer(2, "Note n3, noted on 2026-12-24:\n  Le code du local est 4821\n  depuis lundi"));
    await settle();
    expect(body().value).toBe("Le code du local est 4821\ndepuis lundi");
    expect(focused()).toBe("body");
    expect(element("editor-title").textContent).toBe("Modifier la note");
    body().value = "Le code du local est 1234";
    element("save").click();
    // Read again first: the note may have changed since it was opened.
    expect(hud.posted[2]).toMatchObject({ tool: "notes.read", arguments: { id: "n3" } });
    hud.hear(answer(3, "Note n3, noted on 2026-12-24:\n  Le code du local est 4821\n  depuis lundi"));
    await settle();
    expect(hud.posted[3]).toMatchObject({
      tool: "notes.update",
      arguments: { id: "n3", text: "Le code du local est 1234" },
    });
    hud.hear(answer(4, "Note n3 changed."));
    await settle();
    expect(body().value).toBe("brouillon");
    expect(element("save").textContent).toBe("Ajouter");
    expect(element("cancel").hidden).toBe(true);
  });

  it("gives the editor back on « Annuler », and says when a note cannot be read", async () => {
    const hud = await listed();
    press("Modifier la note « Pointure de Sam : 38 »");
    hud.hear(answer(2, "", "failed"));
    await settle();
    expect(status()).toBe("Jarvis n'a pas pu lire cette note.");
    press("Modifier la note « Pointure de Sam : 38 »");
    hud.hear(answer(3, "Note n1, noted on 2026-12-01:\n  Pointure de Sam : 38"));
    await settle();
    element("cancel").click();
    expect(body().value).toBe("");
    expect(element("editor-title").textContent).toBe("Nouvelle note");
  });

  it("never replaces unseen a note changed by voice since it was opened", async () => {
    const hud = await listed();
    press("Modifier la note « Pointure de Sam : 38 »");
    hud.hear(answer(2, "Note n1, noted on 2026-12-01:\n  Pointure de Sam : 38"));
    await settle();
    body().value = "Pointure de Sam : 38,5";
    element("save").click();
    hud.hear(answer(3, "Note n1, noted on 2026-12-01:\n  Pointure de Sam : 39"));
    await settle();
    expect(hud.posted).toHaveLength(3);
    expect(body().value).toBe("Pointure de Sam : 38,5");
    expect(status()).toContain("Enregistre encore");
    // Saved again, knowing it: the user's text replaces it.
    element("save").click();
    hud.hear(answer(4, "Note n1, noted on 2026-12-01:\n  Pointure de Sam : 39"));
    await settle();
    expect(hud.posted[4]).toMatchObject({ tool: "notes.update", arguments: { text: "Pointure de Sam : 38,5" } });
  });

  it("shows the current text of an untouched note changed by voice, without saving", async () => {
    const hud = await listed();
    press("Modifier la note « Pointure de Sam : 38 »");
    hud.hear(answer(2, "Note n1, noted on 2026-12-01:\n  Pointure de Sam : 38"));
    await settle();
    element("save").click();
    hud.hear(answer(3, "Note n1, noted on 2026-12-01:\n  Pointure de Sam : 39"));
    await settle();
    expect(hud.posted).toHaveLength(3);
    expect(body().value).toBe("Pointure de Sam : 39");
    expect(status()).toContain("Voici son texte actuel");
  });

  it("saves again the words typed while a change was being saved", async () => {
    const hud = await listed();
    press("Modifier la note « Pointure de Sam : 38 »");
    hud.hear(answer(2, "Note n1, noted on 2026-12-01:\n  Pointure de Sam : 38"));
    await settle();
    body().value = "Pointure de Sam : 39\n";
    element("save").click();
    hud.hear(answer(3, "Note n1, noted on 2026-12-01:\n  Pointure de Sam : 38"));
    await settle();
    body().value = "Pointure de Sam : 40";
    hud.hear(answer(4, "Note n1 changed."));
    await settle();
    element("save").click();
    hud.hear(answer(5, "Note n1, noted on 2026-12-01:\n  Pointure de Sam : 39"));
    await settle();
    expect(hud.posted[5]).toMatchObject({ tool: "notes.update", arguments: { text: "Pointure de Sam : 40" } });
  });

  it("never replaces words not saved yet with another note's", async () => {
    const hud = await listed();
    press("Modifier la note « Pointure de Sam : 38 »");
    hud.hear(answer(2, "Note n1, noted on 2026-12-01:\n  Pointure de Sam : 38"));
    await settle();
    body().value = "Pointure de Sam : 39";
    press("Modifier la note « Le code du local est 4821 »");
    expect(hud.posted).toHaveLength(2);
    expect(status()).toBe("Enregistre ou annule d'abord la modification en cours.");
    press("Modifier la note « Pointure de Sam : 38 »");
    expect(body().value).toBe("Pointure de Sam : 39");
    expect(focused()).toBe("body");
    element("cancel").click();
    expect(status()).toBe("");
  });

  it("keeps words typed while another note is being read", async () => {
    const hud = await listed();
    press("Modifier la note « Pointure de Sam : 38 »");
    hud.hear(answer(2, "Note n1, noted on 2026-12-01:\n  Pointure de Sam : 38"));
    await settle();
    press("Modifier la note « Le code du local est 4821 »");
    body().value = "Pointure de Sam : 39";
    hud.hear(answer(3, "Note n3, noted on 2026-12-24:\n  Le code du local est 4821"));
    await settle();
    expect(body().value).toBe("Pointure de Sam : 39");
    expect(status()).toBe("Enregistre ou annule d'abord la modification en cours.");
  });

  it("hides « Annuler » while adding, whatever the HUD's sheet gives a button", () => {
    expect(kit).toMatch(/button\[hidden\]\s*\{\s*display: none;/);
  });

  it("keeps what the user wrote when a change is refused, and says so", async () => {
    const hud = await listed();
    body().value = "à garder";
    element("save").click();
    hud.hear(answer(2, "500 notes are kept at most", "failed"));
    await settle();
    expect(status()).toBe("Jarvis n'a pas pu faire ce changement.");
    expect(body().value).toBe("à garder");
    expect(document.querySelector('button[aria-disabled="true"]')).toBeNull();
  });

  it("removes one only after a second press on the note shown, and keeps it on « Garder »", async () => {
    const hud = await listed();
    press("Effacer la note « Idée cadeau : un livre »");
    expect(hud.posted).toHaveLength(1);
    expect(focused()).toBe("Garder la note « Idée cadeau : un livre »");
    expect(find("Effacer la note « Idée cadeau : un livre » pour de bon").closest("li")!.textContent).toContain(
      "Idée cadeau : un livre",
    );
    expect(document.querySelector("#list .question")!.textContent).toBe("Effacer cette note ?");
    press("Garder la note « Idée cadeau : un livre »");
    expect(focused()).toBe("Effacer la note « Idée cadeau : un livre »");
    expect(document.querySelector("#list .question")).toBeNull();
  });

  it("gives the focus to the next note once one is removed", async () => {
    const hud = await listed();
    press("Effacer la note « Idée cadeau : un livre »");
    press("Effacer la note « Idée cadeau : un livre » pour de bon");
    expect(hud.posted[1]).toEqual({
      type: "call",
      id: 2,
      tool: "notes.remove",
      arguments: { id: "n2" },
      label: "Effacer la note « Idée cadeau : un livre »",
    });
    // Jarvis's card takes the focus from the page.
    (document.activeElement as HTMLElement).blur();
    hud.hear({ type: "changed" });
    hud.hear(answer(2, "Note n2 removed."));
    hud.hear(answer(3, without("n2")));
    await settle();
    expect(focused()).toBe("Modifier la note « Pointure de Sam : 38 »");
  });

  it("leaves the focus where the user moved it during a removal", async () => {
    const hud = await listed();
    press("Effacer la note « Idée cadeau : un livre »");
    press("Effacer la note « Idée cadeau : un livre » pour de bon");
    find("Modifier la note « Le code du local est 4821 »").focus();
    hud.hear({ type: "changed" });
    hud.hear(answer(2, "Note n2 removed."));
    hud.hear(answer(3, without("n2")));
    await settle();
    expect(focused()).toBe("Modifier la note « Le code du local est 4821 »");
  });

  it("gives the focus to the search once the last note is removed", async () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    hud.hear(answer(1, "1 note, the newest first:\n- n1: « seule » (2026-12-24)"));
    await settle();
    press("Effacer la note « seule »");
    press("Effacer la note « seule » pour de bon");
    hud.hear({ type: "changed" });
    hud.hear(answer(2, "Note n1 removed."));
    hud.hear(answer(3, "The user has no note."));
    await settle();
    expect(focused()).toBe("search");
    expect(status()).toBe("Aucune note pour l'instant.");
  });

  it("keeps the note and the focus when its removal is refused", async () => {
    const hud = await listed();
    press("Effacer la note « Pointure de Sam : 38 »");
    press("Effacer la note « Pointure de Sam : 38 » pour de bon");
    // The note asked about stays marked while Jarvis's card is open.
    expect(document.querySelector("#list .question")!.closest("li")!.dataset.id).toBe("n1");
    // A second press while the first runs sends nothing.
    press("Modifier la note « Le code du local est 4821 »");
    expect(hud.posted).toHaveLength(2);
    (document.activeElement as HTMLElement).blur();
    hud.hear(answer(2, "", "refused"));
    await settle();
    expect(focused()).toBe("Effacer la note « Pointure de Sam : 38 »");
    expect(texts()).toHaveLength(3);
    expect(status()).toBe("Jarvis n'a pas pu faire ce changement.");
    expect(document.querySelector("#list .question")).toBeNull();
  });

  it("shows a note added by voice, keeping the search, the text being written and the focus", async () => {
    const hud = await listed();
    type("code");
    hud.hear(answer(2, LIST));
    await settle();
    body().value = "en cours";
    find("Modifier la note « Idée cadeau : un livre »").focus();
    hud.hear({ type: "changed" });
    expect(hud.posted[2]).toMatchObject({ tool: "notes.list", arguments: { query: "code" } });
    hud.hear(answer(3, LIST.replace("first:", "first:\n- n4: « Code du garage : 77 » (2026-12-24)")));
    await settle();
    expect(texts()[0]).toBe("Code du garage : 77");
    expect(element<HTMLInputElement>("search").value).toBe("code");
    expect(body().value).toBe("en cours");
    expect(focused()).toBe("Modifier la note « Idée cadeau : un livre »");
  });

  it("says when the listing is cut, and when it could not be read", async () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    hud.hear(answer(1, LIST.replace("3 notes, the newest first:", "60 notes; only the 50 newest are listed:")));
    await settle();
    expect(element("more").textContent).toContain("Seules les 50 notes");
    hud.hear({ type: "changed" });
    hud.hear(answer(2, "", "failed"));
    await settle();
    expect(status()).toBe("Jarvis n'a pas pu lire tes notes.");
    expect(texts()).toHaveLength(3);
  });

  it("speaks English when Jarvis does", async () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "en", theme: {} });
    hud.hear(answer(1, LIST));
    await settle();
    expect(document.documentElement.lang).toBe("en");
    expect(element("save").textContent).toBe("Add");
    expect(find('Edit the note "Pointure de Sam : 38"')).toBeDefined();
  });
});

describe("the plugin's texts", () => {
  it("are read line by line, a whole note without the shift of its lines", () => {
    expect(parseList(LIST).notes[0]).toEqual({ id: "n3", extract: "Le code du local est 4821", date: "2026-12-24" });
    expect(parseList("The user has no note.")).toEqual({ notes: [], none: true, cut: null });
    expect(parseNote("Note n1, noted on 2026-12-24:\n  - n2: « un »\n  \n    retrait")).toBe("- n2: « un »\n\n  retrait");
    expect(parseNote("no note has that id")).toBeNull();
    expect([...short("é".repeat(80))]).toHaveLength(41);
    // The longest label fits the HUD's bound.
    expect(`Modifier la note « ${short("🎁".repeat(80))} »`.length).toBeLessThanOrEqual(120);
  });
});
