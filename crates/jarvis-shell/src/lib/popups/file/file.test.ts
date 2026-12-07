// @vitest-environment happy-dom
// « Fichier modifié » (JAR-162): the file, where and when, the diff as it
// is given, and the undo through its owner.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import { find, render } from "../../ui/test/mount";
import { AT_REST } from "../motion";
import type { FileChange } from "./change";
import FileChangePopup from "./FileChangePopup.svelte";
import UndoFixture from "./test/UndoFixture.svelte";

const change: FileChange = {
  file: "jest.config.js",
  folder: "~/projets/api",
  changedAtMs: 0,
  lines: [
    { kind: "kept", oldNumber: 13, newNumber: 13, text: "  testEnvironment: 'node'," },
    { kind: "removed", oldNumber: 14, text: "  testTimeout: 5000," },
    { kind: "added", newNumber: 14, text: "  testTimeout: 20000," },
    { kind: "kept", oldNumber: 15, newNumber: 15, text: "  setupFiles: ['./test/setup.js']," },
  ],
};

function popup(props: Partial<Parameters<typeof render<typeof FileChangePopup>>[1]> = {}) {
  return render(FileChangePopup, {
    change,
    status: { kind: "applied" },
    motion: AT_REST,
    nowMs: 10_000,
    openedAtMs: 0,
    reducedMotion: false,
    onundo: () => {},
    onopen: () => {},
    onclose: () => {},
    ...props,
  });
}

function button(root: HTMLElement, label: string): HTMLButtonElement {
  const found = [...root.querySelectorAll("button")].find((b) => b.textContent?.trim() === label);
  if (!found) throw new Error(`no button ${label}`);
  return found;
}

describe("FileChangePopup", () => {
  it("names the file, where and when it was changed, and keeps an undo", () => {
    const root = popup();
    expect(find(root, "h2").textContent).toBe("Jarvis a modifié jest.config.js");
    expect(find(root, ".subtitle").textContent).toBe("Dans ~/projets/api, il y a quelques secondes");
    expect(find(root, ".privacy").textContent).toBe(
      "La modification reste annulable un moment, et une copie de l'ancienne version est gardée.",
    );
  });

  it("shows the lines it is given, in order, with their number, sign and kind", () => {
    const lines = [...popup().querySelectorAll(".line")];
    expect(lines.map((l) => l.className.split(" ").filter((c) => c !== "line" && !c.startsWith("s-"))[0])).toEqual([
      "kept",
      "removed",
      "added",
      "kept",
    ]);
    expect(lines.map((l) => l.querySelector(".number")?.textContent)).toEqual(["13", "14", "14", "15"]);
    expect(lines.map((l) => l.querySelector(".sign")?.textContent)).toEqual(["", "−", "+", ""]);
    // A screen reader hears the kind, which the colors and the sign show.
    expect(lines[1].querySelector(".visually-hidden")?.textContent).toContain("ligne 14, retirée");
    expect(lines[2].querySelector(".visually-hidden")?.textContent).toContain("ligne 14, ajoutée");
    expect(lines[2].querySelector(".text")?.textContent).toContain("  testTimeout: 20000,");
  });

  it("shows a line's text as text, never as HTML", () => {
    const root = popup({ change: { ...change, lines: [{ kind: "added", newNumber: 1, text: "<img src=x onerror=alert(1)>" }] } });
    expect(root.querySelector(".diff img")).toBeNull();
  });

  it("asks its owner to undo and to open the file", () => {
    const onundo = vi.fn();
    const onopen = vi.fn();
    const root = popup({ onundo, onopen });
    button(root, "Annuler la modification").click();
    button(root, "Ouvrir le fichier").click();
    expect(onundo).toHaveBeenCalledTimes(1);
    expect(onopen).toHaveBeenCalledTimes(1);
  });

  it("says the undo is under way and does not ask twice", () => {
    const onundo = vi.fn();
    const root = popup({ status: { kind: "undoing" }, onundo });
    const busy = button(root, "Annulation…");
    expect(busy.getAttribute("aria-disabled")).toBe("true");
    busy.click();
    expect(onundo).not.toHaveBeenCalled();
  });

  it("once undone, says so, drops the undo, folds the added line away and reads the file as it is", () => {
    const root = popup({ status: { kind: "undone", atMs: 0 } });
    expect(find(root, '[role="status"]').textContent).toBe(
      "Modification annulée : jest.config.js a retrouvé sa version d'avant.",
    );
    expect([...root.querySelectorAll(".actions button")].map((b) => b.textContent?.trim())).toEqual(["Ouvrir le fichier"]);
    const [, removed, added] = [...root.querySelectorAll<HTMLElement>(".line")];
    expect(added.getAttribute("aria-hidden")).toBe("true");
    expect(added.style.opacity).toBe("0");
    expect(removed.querySelector(".visually-hidden")?.textContent).toContain("inchangée");
    expect(find(root, ".diff").getAttribute("style")).toContain("--undo: 1");
  });

  it("once undone, numbers the kept lines as in the file restored", () => {
    const grown: FileChange = {
      ...change,
      lines: [
        { kind: "removed", oldNumber: 14, text: "  testTimeout: 5000," },
        { kind: "added", newNumber: 14, text: "  testTimeout: 20000," },
        { kind: "added", newNumber: 15, text: "  slowTestThreshold: 10," },
        { kind: "kept", oldNumber: 15, newNumber: 16, text: "  setupFiles: []," },
      ],
    };
    const numbers = (root: HTMLElement) => [...root.querySelectorAll(".number")].map((n) => n.textContent);
    expect(numbers(popup({ change: grown }))).toEqual(["14", "14", "15", "16"]);
    const undone = popup({ change: grown, status: { kind: "undone", atMs: 0 } });
    expect(numbers(undone)[3]).toBe("15");
    expect(undone.querySelectorAll(".visually-hidden")[3].textContent).toContain("ligne 15");
  });

  it("gives the focus to « Ouvrir le fichier » when the undo button it was on goes", () => {
    const root = render(UndoFixture, { change });
    button(root, "Annulation…").focus();
    // A click from a script leaves the focus where it is.
    find(root, ".restored").click();
    flushSync();
    expect(document.activeElement).toBe(button(root, "Ouvrir le fichier"));
  });
});
