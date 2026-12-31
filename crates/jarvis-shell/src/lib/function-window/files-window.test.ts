// @vitest-environment happy-dom
// The files' window, as the plugin builds it (`plugins/files/window`):
// mounted on its own page, it lists the last changes of `files.recent`'s
// journal, newest first, reads them again whenever Jarvis says the files may
// have changed, says when there is none or when they could not be read, and
// asks the HUD for « Confidentialité » on its button.
import { beforeEach, describe, expect, it } from "vitest";
import page from "../../../../../plugins/files/window/index.html?raw";
import { describe as line, parseRecent, split, words } from "../../../../../plugins/files/window/recent.js";
import { start } from "../../../../../plugins/files/window/window.js";

/** `files.recent`'s text, as the plugin writes it: newest first. */
const RECENT = JSON.stringify({
  changes: [
    { at: 1_765_720_800, action: "rename", path: "/home/léa/Images/photo1.jpg", to: "/home/léa/Images/plage.jpg" },
    { at: 1_765_717_200, action: "move", path: "/home/léa/Téléchargements/facture.pdf", to: "/home/léa/Documents/facture.pdf" },
    { at: 1_765_713_600, action: "write", path: "/home/léa/Documents/courses.txt" },
  ],
});

/** The page's port to the HUD: what it posted, and a way to answer it. */
function port() {
  const posted: Record<string, unknown>[] = [];
  let hear: (data: unknown) => void = () => {};
  return {
    posted,
    port: {
      post: (message: unknown) => {
        const data = message as Record<string, unknown>;
        if (data.type !== "ready") posted.push(data);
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

function lines(): string[] {
  return [...document.querySelectorAll("#list .what")].map((node) => node.textContent ?? "");
}

beforeEach(() => {
  document.head.querySelectorAll("style").forEach((sheet) => sheet.remove());
  document.documentElement.removeAttribute("style");
  document.body.innerHTML = /<body>([\s\S]*)<\/body>/.exec(page)![1];
});

describe("the files' window", () => {
  it("takes new sizes without drawing its list again", async () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    hud.hear(answer(1, RECENT));
    await settle();
    const first = document.querySelector("#list .what");
    hud.hear({ type: "theme", theme: { "--space-12": "calc(12 * 1.1px)" } });
    expect(document.documentElement.style.getPropertyValue("--space-12")).toBe("calc(12 * 1.1px)");
    expect(document.querySelector("#list .what")).toBe(first);
  });

  it("lists the last changes once the HUD said hello, newest first, each with its folder", async () => {
    const hud = port();
    start(document, hud.port);
    expect(hud.posted).toEqual([]);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    expect(status()).toBe("Lecture des derniers changements…");
    expect(document.querySelector("main")!.getAttribute("aria-busy")).toBe("true");
    expect(hud.posted).toEqual([
      { type: "call", id: 1, tool: "files.recent", arguments: {}, label: "Lire les derniers changements de fichiers" },
    ]);
    hud.hear(answer(1, RECENT));
    await settle();
    expect(status()).toBe("");
    expect(document.querySelector("main")!.hasAttribute("aria-busy")).toBe(false);
    expect(lines()).toEqual(["Renommé · photo1.jpg → plage.jpg", "Déplacé · facture.pdf", "Écrit · courses.txt"]);
    const where = [...document.querySelectorAll("#list .where")].map((node) => node.textContent ?? "");
    expect(where[0]).toMatch(/^\/home\/léa\/Images · /);
    expect(where[1]).toMatch(/^\/home\/léa\/Téléchargements → \/home\/léa\/Documents · /);
  });

  it("says when Jarvis changed nothing yet, and when the journal could not be read", async () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    hud.hear(answer(1, '{"changes":[]}'));
    await settle();
    expect(status()).toBe("Jarvis n'a encore rien changé dans tes fichiers.");
    hud.hear({ type: "changed" });
    hud.hear(answer(2, "unreadable journal", "failed"));
    await settle();
    expect(status()).toBe("Jarvis n'a pas pu lire ses derniers changements.");
  });

  it("reads the journal again when Jarvis says the files changed, once at a time", async () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    hud.hear({ type: "changed" });
    hud.hear({ type: "changed" });
    expect(hud.posted).toHaveLength(1);
    hud.hear(answer(1, '{"changes":[]}'));
    await settle();
    expect(hud.posted).toHaveLength(2);
    hud.hear(answer(2, RECENT));
    await settle();
    expect(lines()).toHaveLength(3);
  });

  it("asks the HUD for « Confidentialité » on its button", async () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    document.getElementById("folders")!.click();
    expect(hud.posted.at(-1)).toEqual({ type: "open", place: "privacy" });
  });

  it("speaks English when Jarvis does", async () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "en", theme: {} });
    hud.hear(answer(1, RECENT));
    await settle();
    expect(document.getElementById("folders")!.textContent).toBe("Open Privacy");
    expect(document.getElementById("list-title")!.textContent).toBe("Last changes");
    expect(lines()[2]).toBe("Written · courses.txt");
  });
});

describe("files.recent's text", () => {
  it("keeps only the changes it can show", () => {
    const text = JSON.stringify({
      changes: [
        { at: 1, action: "write", path: "/a.txt" },
        { at: 2, action: "chmod", path: "/b.txt" },
        { at: 3, action: "delete" },
        { at: "4", action: "delete", path: "/c.txt" },
      ],
    });
    expect(parseRecent(text)).toEqual([{ at: 1, action: "write", path: "/a.txt" }]);
    expect(parseRecent("not json")).toEqual([]);
    expect(parseRecent("null")).toEqual([]);
  });

  it("splits a path of either system into its name and its folder", () => {
    expect(split("/home/léa/a.txt")).toEqual({ name: "a.txt", folder: "/home/léa" });
    expect(split("C:\\Users\\Léa\\a.txt")).toEqual({ name: "a.txt", folder: "C:\\Users\\Léa" });
    expect(split("/a.txt")).toEqual({ name: "a.txt", folder: "/" });
  });

  it("shows a deleted file in its folder", () => {
    const shown = line({ at: 0, action: "delete", path: "/home/léa/brouillon.txt" }, words("fr"));
    expect(shown.what).toBe("Supprimé · brouillon.txt");
    expect(shown.where.startsWith("/home/léa · ")).toBe(true);
  });
});
