// @vitest-environment happy-dom
// The Activity panel as rendered: one line per step, how it stands, and a
// line coming in grown from nothing.
import { describe, expect, it } from "vitest";
import { find, render } from "../../ui/test/mount";
import type { ActivityLine } from "./activity";
import ActivityPanel from "./ActivityPanel.svelte";

const line = (id: string, label: string, extra: Partial<ActivityLine> = {}): ActivityLine => ({
  id,
  label,
  lang: "fr",
  state: "done",
  durationMs: 1_200,
  progress: null,
  shownAtMs: null,
  changedAtMs: null,
  ...extra,
});

const rows = [
  line("a", "Chercher « météo Lyon »"),
  line("b", "Chercher « pluie Lyon »", { state: "running", durationMs: null, shownAtMs: 10_000 }),
];

describe("ActivityPanel", () => {
  it("draws one line per step with how it stands, under the count of the earlier ones", () => {
    const root = render(ActivityPanel, { rows, earlier: 2, nowMs: 20_000, still: false });
    expect(find(root, ".earlier").textContent).toBe("2 avant");
    const lines = [...root.querySelectorAll(".rows > li")];
    expect(lines.map((li) => [li.classList.contains("running"), find(li, ".label").textContent, find(li, ".status").textContent])).toEqual([
      [false, "Chercher « météo Lyon »", "1,2 s"],
      [true, "Chercher « pluie Lyon »", "en cours"],
    ]);
  });

  it("counts the steps past the last line under the list", () => {
    const root = render(ActivityPanel, { rows, earlier: 0, later: 3, nowMs: 20_000, still: false });
    expect(find(root, ".later").textContent).toBe("3 après");
  });

  it("grows a line coming in from nothing, and draws the others in place", () => {
    const root = render(ActivityPanel, { rows, earlier: 0, nowMs: 10_000, still: false });
    const [placed, coming] = root.querySelectorAll<HTMLElement>(".rows > li");
    expect(coming.classList).toContain("moving");
    expect(coming.style.gridTemplateRows).toBe("0fr");
    expect(coming.style.opacity).toBe("0");
    expect(placed.classList).not.toContain("moving");
    expect(placed.style.gridTemplateRows).toBe("");
  });

  it("draws every line in place with reduced motion", () => {
    const root = render(ActivityPanel, { rows, earlier: 0, nowMs: 10_000, still: true });
    expect(root.querySelectorAll(".moving")).toHaveLength(0);
  });
});
