// @vitest-environment happy-dom
// The diff of a changed file: the lines as they are given, and the file as
// it is once the change is undone.
import { describe, expect, it } from "vitest";
import { find, render } from "../../ui/test/mount";
import type { FileChange } from "./change";
import Diff from "./Diff.svelte";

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

function diff(props: Partial<Parameters<typeof render<typeof Diff>>[1]> = {}) {
  return render(Diff, {
    lines: change.lines,
    status: { kind: "applied" },
    nowMs: 10_000,
    openedAtMs: 0,
    reducedMotion: false,
    ...props,
  });
}

describe("Diff", () => {
  it("shows the lines it is given, in order, with their number, sign and kind", () => {
    const lines = [...diff().querySelectorAll(".line")];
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
    const root = diff({ lines: [{ kind: "added", newNumber: 1, text: "<img src=x onerror=alert(1)>" }] });
    expect(root.querySelector(".diff img")).toBeNull();
  });

  it("once undone, folds the added line away and reads the file as it is", () => {
    const root = diff({ status: { kind: "undone", atMs: 0 } });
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
    expect(numbers(diff({ lines: grown.lines }))).toEqual(["14", "14", "15", "16"]);
    const undone = diff({ lines: grown.lines, status: { kind: "undone", atMs: 0 } });
    expect(numbers(undone)[3]).toBe("15");
    expect(undone.querySelectorAll(".visually-hidden")[3].textContent).toContain("ligne 15");
  });
});
