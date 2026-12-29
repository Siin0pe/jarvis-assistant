// @vitest-environment happy-dom
// The Activity panel as rendered: one box per tool run in a row, its calls
// listed under its head, and a line coming in grown from nothing.
import { describe, expect, it } from "vitest";
import { find, render } from "../../ui/test/mount";
import type { ActivityLine, ActivityRow } from "./activity";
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

const box: ActivityRow = {
  ...line("a", "Chercher sur le web", { state: "running", durationMs: null }),
  steps: [line("a", "Chercher « météo Lyon »"), line("b", "Chercher « pluie Lyon »", { state: "running", durationMs: null, shownAtMs: 10_000 })],
  earlier: 1,
};

describe("ActivityPanel", () => {
  it("draws a tool's calls in a row as one box: its head, then each call with how it stands", () => {
    const root = render(ActivityPanel, { rows: [box], earlier: 0, nowMs: 20_000, still: false });
    const rows = root.querySelectorAll(".rows > li");
    expect(rows).toHaveLength(1);
    expect(find(rows[0], ".head .label").textContent).toBe("Chercher sur le web");
    expect(find(rows[0], ".head .status").textContent).toBe("en cours");
    const calls = [...rows[0].querySelectorAll(".steps > li")].map((li) => li.textContent?.trim());
    expect(calls).toEqual(["1 étape plus tôt", "Chercher « météo Lyon »1,2 s", "Chercher « pluie Lyon »en cours"]);
  });

  it("grows a line coming in from nothing, and draws the others in place", () => {
    const root = render(ActivityPanel, { rows: [box], earlier: 0, nowMs: 10_000, still: false });
    const [, coming] = root.querySelectorAll<HTMLElement>(".steps > li:not(.earlier-steps)");
    expect(coming.classList).toContain("moving");
    expect(coming.style.gridTemplateRows).toBe("0fr");
    expect(coming.style.opacity).toBe("0");
    const head = find<HTMLElement>(root, ".rows > li");
    expect(head.classList).not.toContain("moving");
    expect(head.style.gridTemplateRows).toBe("");
  });

  it("draws every line in place with reduced motion", () => {
    const root = render(ActivityPanel, { rows: [box], earlier: 0, nowMs: 10_000, still: true });
    expect(root.querySelectorAll(".moving")).toHaveLength(0);
  });
});
