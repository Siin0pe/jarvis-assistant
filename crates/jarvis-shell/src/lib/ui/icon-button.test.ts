// @vitest-environment happy-dom
// The icon button, its tooltip and the icon set: what a screen reader is
// told, and what Escape closes.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import FoldedMessage from "./FoldedMessage.svelte";
import IconButton from "./IconButton.svelte";
import { ICONS } from "./icons";
import { find, render } from "./test/mount";

function escape(from: EventTarget): KeyboardEvent {
  const event = new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
  from.dispatchEvent(event);
  flushSync();
  return event;
}

describe("IconButton", () => {
  it("is a named button that does not submit a form, with its drawing hidden from a screen reader", () => {
    const onclick = vi.fn();
    const button = find<HTMLButtonElement>(render(IconButton, { label: "Historique", icon: "history", onclick }), "button");
    expect(button.type).toBe("button");
    expect(button.getAttribute("aria-label")).toBe("Historique");
    expect(button.hasAttribute("aria-pressed")).toBe(false);
    expect(find(button, "svg").getAttribute("aria-hidden")).toBe("true");
    expect(find(button, "path").getAttribute("d")).toBe(ICONS.history);
    button.click();
    expect(onclick).toHaveBeenCalledTimes(1);
  });

  it("says whether a toggle is pressed", () => {
    for (const pressed of [true, false]) {
      const root = render(IconButton, { label: "Couper le micro", icon: "mic", pressed });
      expect(find(root, "button").getAttribute("aria-pressed")).toBe(String(pressed));
    }
  });

  it("closes its tooltip on Escape without the screen hearing it, until it is focused again", () => {
    const heard = vi.fn();
    window.addEventListener("keydown", heard);
    const root = render(IconButton, { label: "Aide", icon: "help", tip: "below-end" });
    const button = find<HTMLButtonElement>(root, "button");
    const tooltip = find(button, ".tooltip");
    button.focus();
    flushSync();
    expect(tooltip.textContent).toBe("Aide");
    expect(tooltip.classList).not.toContain("dismissed");

    expect(escape(button).defaultPrevented).toBe(true);
    expect(tooltip.classList).toContain("dismissed");
    expect(heard).not.toHaveBeenCalled();
    // Closed, the next Escape is the screen's.
    expect(escape(button).defaultPrevented).toBe(false);
    expect(heard).toHaveBeenCalledTimes(1);

    button.blur();
    button.focus();
    button.dispatchEvent(new FocusEvent("focusin", { bubbles: true }));
    flushSync();
    expect(tooltip.classList).not.toContain("dismissed");
    window.removeEventListener("keydown", heard);
  });

  it("leaves Escape to an input method that is composing", () => {
    const root = render(IconButton, { label: "Aide", icon: "help", tip: "below-end" });
    const button = find<HTMLButtonElement>(root, "button");
    button.focus();
    flushSync();
    const event = new KeyboardEvent("keydown", { key: "Escape", isComposing: true, bubbles: true, cancelable: true });
    button.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(false);
  });

  it("lets Escape through while no tooltip is open", () => {
    const root = render(IconButton, { label: "Aide", icon: "help", tip: "below-end" });
    expect(escape(find(root, "button")).defaultPrevented).toBe(false);
  });
});

describe("FoldedMessage", () => {
  it("is a button holding the message's line, that unfolds it", () => {
    const onclick = vi.fn();
    const button = find<HTMLButtonElement>(
      render(FoldedMessage, { message: "Le disque est presque plein.", hint: "Afficher", onclick }),
      "button",
    );
    expect(button.textContent?.trim()).toBe("Le disque est presque plein.");
    expect(button.title).toBe("Afficher");
    button.click();
    expect(onclick).toHaveBeenCalledTimes(1);
  });
});
