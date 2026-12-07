// @vitest-environment happy-dom
// « Regarder l'écran » (JAR-162): the area and its scan line, the toolbar's
// modes and « Regarder », and the answer card with its actions.
import { describe, expect, it, vi } from "vitest";
import { find, render } from "../../ui/test/mount";
import ScreenLookPopup from "./ScreenLookPopup.svelte";

const answer = {
  question: "Qu'est-ce qui cloche sur ce graphique ?",
  answer: "La dernière barre chute nettement.",
};

function look(props: Partial<Parameters<typeof render<typeof ScreenLookPopup>>[1]> = {}) {
  return render(ScreenLookPopup, {
    mode: "zone",
    rect: { x: 112, y: 130, width: 728, height: 340 },
    phase: "choosing",
    nowMs: 5_000,
    shownAtMs: 0,
    lookedAtMs: null,
    card: null,
    reducedMotion: false,
    onmode: () => {},
    onlook: () => {},
    onsave: () => {},
    onlookelsewhere: () => {},
    onclose: () => {},
    ...props,
  });
}

function buttons(root: HTMLElement): Record<string, HTMLButtonElement> {
  return Object.fromEntries([...root.querySelectorAll("button")].map((b) => [b.textContent?.trim() ?? "", b]));
}

describe("ScreenLookPopup", () => {
  it("places the area and its toolbar 20 px under it", () => {
    const root = look();
    const area = find(root, ".selection").getAttribute("style") ?? "";
    expect(area).toContain("left: 112px");
    expect(area).toContain("top: 130px");
    expect(area).toContain("width: 728px");
    expect(area).toContain("height: 340px");
    const toolbar = find(root, '[role="group"]');
    expect(toolbar.getAttribute("aria-label")).toBe("Zone à regarder");
    expect(toolbar.getAttribute("style")).toContain("--top: 490px");
  });

  it("presses the chosen mode, and asks its owner for another or for the look", () => {
    const onmode = vi.fn();
    const onlook = vi.fn();
    const root = look({ mode: "window", onmode, onlook });
    const all = buttons(root);
    expect(all["Fenêtre"].getAttribute("aria-pressed")).toBe("true");
    expect(all["Zone"].getAttribute("aria-pressed")).toBe("false");
    all["Écran entier"].click();
    expect(onmode).toHaveBeenCalledWith("screen");
    all["Regarder"].click();
    expect(onlook).toHaveBeenCalledTimes(1);
  });

  it("runs the scan line only while Jarvis looks, says so, and lets nothing be pressed meanwhile", () => {
    expect(look({ phase: "choosing", lookedAtMs: 1_000 }).querySelector(".scan")).toBeNull();
    const onlook = vi.fn();
    const onmode = vi.fn();
    const root = look({ phase: "looking", lookedAtMs: 4_000, onlook, onmode });
    expect(root.querySelector(".scan")).not.toBeNull();
    expect(find(root, '[role="status"]').textContent).toBe("Jarvis regarde la zone choisie.");
    const all = buttons(root);
    const busy = all["Jarvis regarde…"];
    expect(busy.getAttribute("aria-disabled")).toBe("true");
    busy.click();
    all["Zone"].click();
    expect(onlook).not.toHaveBeenCalled();
    expect(onmode).not.toHaveBeenCalled();
    // Still focusable: `aria-disabled`, not `disabled`.
    expect(busy.disabled).toBe(false);
  });

  it("shows no scan line with reduced motion", () => {
    expect(look({ phase: "looking", lookedAtMs: 4_000, reducedMotion: true }).querySelector(".scan")).toBeNull();
  });

  it("brings the toolbar in 0.4 s after the area", () => {
    expect(look({ nowMs: 399 }).querySelector('[role="group"]')).toBeNull();
    expect(look({ nowMs: 400 }).querySelector('[role="group"]')).not.toBeNull();
  });

  it("answers in a card named by the question, with the privacy line and both actions", () => {
    const onsave = vi.fn();
    const onlookelsewhere = vi.fn();
    const root = look({
      phase: "answered",
      card: { answer, times: { openedAtMs: 0, closedAtMs: null } },
      onsave,
      onlookelsewhere,
    });
    const dialog = find<HTMLDialogElement>(root, "dialog");
    expect(find(root, "h2").textContent).toBe(answer.question);
    expect(find(root, "h2").classList.contains("question")).toBe(true);
    expect(find(root, ".answer").textContent).toBe(answer.answer);
    const privacy = find(root, `#${CSS.escape(dialog.getAttribute("aria-describedby") ?? "")}`);
    expect(privacy.textContent).toBe("Image analysée sur cet ordinateur, non enregistrée.");
    const all = buttons(root);
    all["Enregistrer l'image"].click();
    all["Regarder ailleurs"].click();
    expect(onsave).toHaveBeenCalledTimes(1);
    expect(onlookelsewhere).toHaveBeenCalledTimes(1);
  });

  it("has no card before the answer, nor once its leave has ended", () => {
    expect(look().querySelector("dialog")).toBeNull();
    const gone = look({ card: { answer, times: { openedAtMs: 0, closedAtMs: 1_000 } } });
    expect(gone.querySelector("dialog")).toBeNull();
  });
});
