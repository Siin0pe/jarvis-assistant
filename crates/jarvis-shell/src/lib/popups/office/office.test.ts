// @vitest-environment happy-dom
// The Office surfaces (JAR-163): the numbered changes that come in one after
// another on the HUD's clock, the actions off without the plugin, and the
// slide's render shown as an image with its check.
import { describe, expect, it, vi } from "vitest";
import { officeChanges, slideRendered } from "../../demo/mailOffice";
import { texts } from "../../texts";
import { find, render } from "../../ui/test/mount";
import { ENTER } from "../motion";
import ChangeList from "./ChangeList.svelte";
import { CHANGE_ROWS } from "./changes";
import SlideCheck from "./SlideCheck.svelte";

type Props = Parameters<typeof render<typeof ChangeList>>[1];

function list(props: Partial<Props> = {}) {
  return render(ChangeList, { changes: officeChanges, openedAtMs: 0, nowMs: 10_000, reducedMotion: false, ...props });
}

const opacities = (root: HTMLElement) => [...root.querySelectorAll<HTMLElement>("li")].map((li) => Number(li.style.opacity));

describe("ChangeList", () => {
  it("numbers the changes in a list", () => {
    const root = list();
    const rows = [...root.querySelectorAll("ol li")];
    expect(rows.map((row) => row.textContent?.replace(/\s+/g, " ").trim())).toEqual(
      officeChanges.changes.map((change, index) => `${index + 1} ${change}`),
    );
  });

  it("brings the rows in one after another, on the clock", () => {
    const second = CHANGE_ROWS.firstMs + CHANGE_ROWS.everyMs;
    const before = list({ nowMs: CHANGE_ROWS.firstMs - 1 });
    expect(opacities(before)).toEqual([0, 0, 0]);
    // Not there yet for a screen reader either.
    expect([...before.querySelectorAll<HTMLElement>("li")].map((li) => li.style.visibility)).toEqual([
      "hidden",
      "hidden",
      "hidden",
    ]);
    const midway = opacities(list({ nowMs: second + ENTER.durationMs / 2 }));
    expect(midway[0]).toBe(1);
    expect(midway[1]).toBeGreaterThan(0);
    expect(midway[1]).toBeLessThan(1);
    expect(midway[2]).toBe(0);
    expect(opacities(list({ nowMs: second + CHANGE_ROWS.everyMs + ENTER.durationMs }))).toEqual([1, 1, 1]);
  });

  it("shows every row at once with reduced motion", () => {
    expect(opacities(list({ nowMs: 0, reducedMotion: true }))).toEqual([1, 1, 1]);
  });

  it("keeps the actions off, and says so, without the plugin", () => {
    const root = list();
    expect([...root.querySelectorAll("button")].every((b) => b.disabled)).toBe(true);
    expect(root.textContent).toContain(texts.popups.office.actionsUnavailable);
  });

  it("calls the plugin's actions once they are all there", () => {
    const onaccept = vi.fn();
    const onshow = vi.fn();
    const oncancel = vi.fn();
    const root = list({ onaccept, onshow, oncancel });
    const byText = (label: string) => [...root.querySelectorAll("button")].find((b) => b.textContent?.trim() === label);
    byText("Accepter tout")?.click();
    byText("Voir dans Word")?.click();
    byText("Annuler")?.click();
    expect([onaccept, onshow, oncancel].map((f) => f.mock.calls.length)).toEqual([1, 1, 1]);
    expect(root.textContent).not.toContain(texts.popups.office.actionsUnavailable);
  });

  it("names the count and the document in the heading's text", () => {
    expect(texts.popups.office.changes(3, "Rapport T4.docx")).toBe("3 modifications dans Rapport T4.docx");
    expect(texts.popups.office.changes(1, "Rapport T4.docx")).toBe("1 modification dans Rapport T4.docx");
  });
});

describe("SlideCheck", () => {
  it("shows the render as an image, described, with the check's verdict", () => {
    const root = render(SlideCheck, { slide: slideRendered });
    const image = find<HTMLImageElement>(root, "img");
    expect(image.getAttribute("src")).toBe(slideRendered.image);
    expect(image.alt).toBe(slideRendered.alt);
    expect(find(root, "p").textContent).toBe(slideRendered.verdict);
  });
});
