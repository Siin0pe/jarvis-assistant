// @vitest-environment happy-dom
// The mail templates' window, as the plugin builds it
// (`plugins/mail-templates/window`): mounted on its own page, it lists the
// templates from `mail_templates.list`'s result, adds one, changes one in
// the editor, removes one after a second press, lists them again whenever
// Jarvis says they changed, and says in the window what could not be done.
import { beforeEach, describe, expect, it } from "vitest";
import page from "../../../../../plugins/mail-templates/window/index.html?raw";
import { parseList } from "../../../../../plugins/mail-templates/window/templates.js";
import { start } from "../../../../../plugins/mail-templates/window/window.js";

/** `mail_templates.list`'s text, as the plugin writes it. */
const LIST = [
  "Mail templates:",
  "- « Relance devis » · fields: numéro, prénom",
  "  Subject: Devis {numéro}",
  "  Text: Bonjour {prénom},",
  "  ",
  "  le devis {numéro} attend ta réponse.",
  "- « Merci » · no field",
  "  Subject: ",
  "  Text: Merci pour ton aide.",
].join("\n");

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

function status(): string {
  return document.getElementById("status")!.textContent ?? "";
}

function names(): string[] {
  return [...document.querySelectorAll("#list .item > div > .text:first-child")].map((node) => node.textContent ?? "");
}

function field(id: string): HTMLInputElement {
  return document.getElementById(id) as HTMLInputElement;
}

function pressed(label: string): void {
  const button = document.querySelector<HTMLButtonElement>(`button[aria-label="${label}"]`);
  if (button === null) throw new Error(`no button ${label}`);
  button.click();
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

describe("the mail templates' window", () => {
  it("lists the templates once the HUD said hello, each with its subject and its fields", async () => {
    const hud = port();
    start(document, hud.port);
    expect(hud.posted).toEqual([]);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    expect(status()).toBe("Lecture des modèles…");
    expect(hud.posted).toEqual([
      { type: "call", id: 1, tool: "mail_templates.list", arguments: {}, label: "Lister les modèles de mails" },
    ]);
    hud.hear(answer(1, LIST));
    await settle();
    expect(names()).toEqual(["Relance devis", "Merci"]);
    expect([...document.querySelectorAll("#list .subject")].map((node) => node.textContent)).toEqual([
      "Objet : Devis {numéro}",
    ]);
    expect([...document.querySelectorAll("#list .fields")].map((node) => node.textContent)).toEqual([
      "Champs : numéro, prénom",
      "Aucun champ",
    ]);
    const kinds = [...document.querySelectorAll("#list button")].map((button) => button.className);
    expect(new Set(kinds)).toEqual(new Set(["quiet"]));
    expect(status()).toBe("");
  });

  it("adds one with its button, then empties the editor", async () => {
    const hud = await listed();
    field("name").value = "Rendez-vous";
    field("subject").value = "Rendez-vous du {jour}";
    field("body").value = "Bonjour,\nje te propose {jour}.";
    document.getElementById("save")!.click();
    expect(hud.posted[1]).toEqual({
      type: "call",
      id: 2,
      tool: "mail_templates.add",
      arguments: { name: "Rendez-vous", subject: "Rendez-vous du {jour}", body: "Bonjour,\nje te propose {jour}." },
      label: "Ajouter le modèle de mail « Rendez-vous »",
    });
    hud.hear(answer(2, "Template kept."));
    await settle();
    expect(field("name").value).toBe("");
    expect(field("body").value).toBe("");
  });

  it("adds one on Enter in the name, and on Ctrl + Enter in the text only", async () => {
    const hud = await listed();
    field("name").value = "Rendez-vous";
    field("body").value = "Bonjour";
    field("body").dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    expect(hud.posted).toHaveLength(1);
    field("body").dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", ctrlKey: true, bubbles: true }));
    expect(hud.posted[1]).toMatchObject({ tool: "mail_templates.add", arguments: { name: "Rendez-vous" } });
    hud.hear(answer(2, "Template kept."));
    await settle();
    field("name").value = "Merci bis";
    field("body").value = "Merci";
    field("name").dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    expect(hud.posted[2]).toMatchObject({ tool: "mail_templates.add", arguments: { name: "Merci bis" } });
  });

  it("asks for a name and a text to add one", async () => {
    const hud = await listed();
    field("name").value = "Vide";
    document.getElementById("save")!.click();
    expect(hud.posted).toHaveLength(1);
    expect(status()).toBe("Donne un nom et un texte au modèle.");
  });

  it("changes one in the editor, renamed, and goes back to adding", async () => {
    const hud = await listed();
    pressed("Modifier « Relance devis »");
    expect(field("name").value).toBe("Relance devis");
    expect(field("subject").value).toBe("Devis {numéro}");
    expect(field("body").value).toBe("Bonjour {prénom},\n\nle devis {numéro} attend ta réponse.");
    expect(document.getElementById("save")!.textContent).toBe("Enregistrer");
    expect(document.getElementById("cancel")!.hidden).toBe(false);
    expect(document.getElementById("editor-title")!.textContent).toBe("Modifier « Relance devis »");

    field("name").value = "Relance";
    field("body").value = "Bonjour {prénom}, et merci.";
    document.getElementById("save")!.click();
    expect(hud.posted[1]).toEqual({
      type: "call",
      id: 2,
      tool: "mail_templates.update",
      arguments: { name: "Relance devis", newName: "Relance", subject: "Devis {numéro}", body: "Bonjour {prénom}, et merci." },
      label: "Modifier le modèle de mail « Relance devis »",
    });
    hud.hear(answer(2, "Template changed."));
    await settle();
    expect(document.getElementById("save")!.textContent).toBe("Ajouter");
    expect(document.getElementById("cancel")!.hidden).toBe(true);
    expect(document.getElementById("editor-title")!.textContent).toBe("Nouveau modèle");
    expect(field("name").value).toBe("");
  });

  it("keeps the name when it is not changed, and gives the editor back on « Annuler »", async () => {
    const hud = await listed();
    pressed("Modifier « Merci »");
    document.getElementById("save")!.click();
    expect(hud.posted[1]).toMatchObject({ tool: "mail_templates.update", arguments: { name: "Merci", subject: "" } });
    expect(hud.posted[1].arguments).not.toHaveProperty("newName");
    hud.hear(answer(2, "Template changed."));
    await settle();
    pressed("Modifier « Merci »");
    document.getElementById("cancel")!.click();
    expect(field("name").value).toBe("");
    expect(document.getElementById("save")!.textContent).toBe("Ajouter");
  });

  it("keeps what the user wrote when a change is refused, and says so", async () => {
    const hud = await listed();
    pressed("Modifier « Merci »");
    field("name").value = "Relance devis";
    document.getElementById("save")!.click();
    hud.hear(answer(2, "a template is already named « Relance devis »", "failed"));
    await settle();
    expect(status()).toBe("Jarvis n'a pas pu faire ce changement.");
    expect(field("name").value).toBe("Relance devis");
    expect(document.getElementById("save")!.textContent).toBe("Enregistrer");
    expect(document.querySelector('button[aria-disabled="true"]')).toBeNull();
  });

  it("removes one only after a second press, and keeps it on « Garder »", async () => {
    const hud = await listed();
    pressed("Supprimer « Merci »");
    expect(hud.posted).toHaveLength(1);
    expect(document.activeElement?.getAttribute("aria-label")).toBe("Garder « Merci »");
    pressed("Garder « Merci »");
    expect(document.querySelector('button[aria-label="Supprimer « Merci » pour de bon"]')).toBeNull();

    pressed("Supprimer « Merci »");
    pressed("Supprimer « Merci » pour de bon");
    expect(hud.posted[1]).toEqual({
      type: "call",
      id: 2,
      tool: "mail_templates.remove",
      arguments: { name: "Merci" },
      label: "Retirer le modèle de mail « Merci »",
    });
    // A second press while the first runs sends nothing.
    pressed("Supprimer « Relance devis »");
    expect(hud.posted).toHaveLength(2);
    hud.hear({ type: "changed" });
    hud.hear(answer(2, "Template removed."));
    await settle();
    expect(hud.posted[2]).toMatchObject({ tool: "mail_templates.list", id: 3 });
    hud.hear(answer(3, LIST.split("\n").slice(0, 6).join("\n")));
    await settle();
    expect(names()).toEqual(["Relance devis"]);
  });

  it("lists them again after a change made by voice, once while a reading runs", async () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    hud.hear({ type: "changed" });
    hud.hear({ type: "changed" });
    expect(hud.posted).toHaveLength(1);
    hud.hear(answer(1, "The user has no mail template."));
    await settle();
    expect(hud.posted).toHaveLength(2);
    hud.hear(answer(2, LIST));
    await settle();
    expect(names()).toEqual(["Relance devis", "Merci"]);
    expect(hud.posted).toHaveLength(2);
  });

  it("says when there is none, and when the list could not be read", async () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    hud.hear(answer(1, "The user has no mail template."));
    await settle();
    expect(status()).toBe("Aucun modèle pour l'instant.");
    hud.hear({ type: "changed" });
    hud.hear(answer(2, "", "failed"));
    await settle();
    expect(status()).toBe("Jarvis n'a pas pu lire tes modèles.");
  });

  it("speaks English when Jarvis does", async () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "en", theme: {} });
    hud.hear(answer(1, LIST));
    await settle();
    expect(document.documentElement.lang).toBe("en");
    expect(document.getElementById("save")!.textContent).toBe("Add");
    const labels = [...document.querySelectorAll("#list button")].map((b) => b.getAttribute("aria-label"));
    expect(labels).toContain('Edit "Merci"');
  });
});

describe("parseList", () => {
  it("reads a text of several lines and an empty subject, and nothing of another text", () => {
    const [relance, merci] = parseList(LIST);
    expect(relance).toEqual({
      name: "Relance devis",
      fields: ["numéro", "prénom"],
      subject: "Devis {numéro}",
      body: "Bonjour {prénom},\n\nle devis {numéro} attend ta réponse.",
    });
    expect(merci).toEqual({ name: "Merci", fields: [], subject: "", body: "Merci pour ton aide." });
    expect(parseList("The user has no mail template.")).toEqual([]);
  });
});
