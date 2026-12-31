// @vitest-environment happy-dom
// The popup frame: a dialog named by its heading and described by
// its privacy line, modal only at the center, closed by its button or
// Escape through its owner, and the focus taken and given back.
import { flushSync, mount, unmount } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import { find, render, text } from "../ui/test/mount";
import PopupFrame from "./PopupFrame.svelte";
import { AT_REST as atRest } from "./motion";

function frame(props: Partial<Parameters<typeof render<typeof PopupFrame>>[1]> = {}) {
  return render(PopupFrame, {
    placement: "orb",
    title: "Jarvis a modifié jest.config.js",
    motion: atRest,
    onclose: () => {},
    children: text("contenu"),
    ...props,
  });
}

afterEach(() => vi.restoreAllMocks());

/** Mounts a modal frame and returns what unmounts it, for the focus's return. */
function openCenter(): () => void {
  const target = document.createElement("div");
  document.body.append(target);
  const popup = mount(PopupFrame, {
    target,
    props: { placement: "center", title: "Web", motion: atRest, onclose: () => {}, children: text("x") },
  });
  flushSync();
  return () => {
    void unmount(popup);
    flushSync();
  };
}

describe("PopupFrame", () => {
  it("is a dialog named by its heading and described by its privacy line", () => {
    const root = frame({ privacy: "La requête est partie vers le service de recherche." });
    const dialog = find<HTMLDialogElement>(root, "dialog");
    const heading = find(root, "h2");
    expect(dialog.getAttribute("aria-labelledby")).toBe(heading.id);
    const privacy = find(root, `#${CSS.escape(dialog.getAttribute("aria-describedby") ?? "")}`);
    expect(privacy.textContent).toBe("La requête est partie vers le service de recherche.");
    // The privacy line comes last, under the content.
    expect(dialog.lastElementChild).toBe(privacy);
  });

  it("puts the eyebrow above the heading, and a side card at the top asked for", () => {
    const root = frame({ placement: "side", top: 470, eyebrow: "Documents Office" });
    const heading = find(root, "h2");
    // Above the heading's line, which also holds `PopupWeb`'s badge.
    const eyebrow = find(root, ".eyebrow");
    expect(eyebrow.textContent).toBe("Documents Office");
    expect(eyebrow.compareDocumentPosition(heading) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    const dialog = find<HTMLDialogElement>(root, "dialog");
    expect(dialog.style.getPropertyValue("--popup-top")).toBe("470px");
  });

  it("has no description without a privacy line", () => {
    expect(find(frame(), "dialog").hasAttribute("aria-describedby")).toBe(false);
  });

  it("opens modal at the center only", () => {
    // happy-dom does not match `:modal`: watch which opening is asked for.
    const modal = vi.spyOn(HTMLDialogElement.prototype, "showModal");
    const modeless = vi.spyOn(HTMLDialogElement.prototype, "show");
    const center = find<HTMLDialogElement>(frame({ placement: "center" }), "dialog");
    expect(center.open).toBe(true);
    expect(modal).toHaveBeenCalledTimes(1);
    expect(modeless).not.toHaveBeenCalled();
    for (const placement of ["orb", "side"] as const) {
      expect(find<HTMLDialogElement>(frame({ placement }), "dialog").open).toBe(true);
    }
    expect(modal).toHaveBeenCalledTimes(1);
    expect(modeless).toHaveBeenCalledTimes(2);
  });

  it("moves the focus to its heading when modal, and leaves it alone beside the user's work", () => {
    const field = document.createElement("input");
    document.body.append(field);
    field.focus();
    frame({ placement: "orb" });
    expect(document.activeElement).toBe(field);
    const root = frame({ placement: "center" });
    expect(document.activeElement).toBe(find(root, "h2"));
  });

  it("leaves a focus the user moved elsewhere when it closes", () => {
    const opener = document.createElement("button");
    const elsewhere = document.createElement("input");
    document.body.append(opener, elsewhere);
    opener.focus();
    const close = openCenter();
    elsewhere.focus();
    close();
    expect(document.activeElement).toBe(elsewhere);
  });

  it("ignores an Escape that ends an input method's composition", () => {
    const onclose = vi.fn();
    const root = frame({ onclose });
    find(root, "h2").dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", isComposing: true, bubbles: true }));
    expect(onclose).not.toHaveBeenCalled();
  });

  it("gives the focus back to what had it once unmounted", () => {
    const opener = document.createElement("button");
    document.body.append(opener);
    opener.focus();
    const close = openCenter();
    expect(document.activeElement).not.toBe(opener);
    close();
    expect(document.activeElement).toBe(opener);
  });

  it("asks its owner to close on the close button and on Escape, and does not close itself", () => {
    const onclose = vi.fn();
    const root = frame({ placement: "center", onclose });
    const close = find<HTMLButtonElement>(root, "button");
    expect(close.getAttribute("aria-label")).toBe("Fermer");
    close.click();
    const dialog = find<HTMLDialogElement>(root, "dialog");
    const escape = new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
    find(root, "h2").dispatchEvent(escape);
    expect(onclose).toHaveBeenCalledTimes(2);
    expect(escape.defaultPrevented).toBe(true);
    expect(dialog.open).toBe(true);
  });

  it("closes on a press outside a centred window, not on one inside or dragged out of it", () => {
    const onclose = vi.fn();
    const dialog = find<HTMLDialogElement>(frame({ placement: "center", onclose }), "dialog");
    vi.spyOn(dialog, "getBoundingClientRect").mockReturnValue(new DOMRect(100, 100, 400, 300));
    const press = (from: number, to: number) => {
      dialog.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true, clientX: from, clientY: from }));
      dialog.dispatchEvent(new MouseEvent("click", { bubbles: true, clientX: to, clientY: to }));
    };
    press(150, 150);
    press(150, 10);
    expect(onclose).not.toHaveBeenCalled();
    press(10, 10);
    expect(onclose).toHaveBeenCalledTimes(1);
  });

  it("shows a plugin's text as text, never as HTML", () => {
    const root = frame({ title: "<img src=x onerror=alert(1)>", subtitle: "<b>gras</b>" });
    expect(root.querySelector("img")).toBeNull();
    expect(root.querySelector("b")).toBeNull();
    expect(find(root, "h2").textContent).toBe("<img src=x onerror=alert(1)>");
  });

  it("applies its motion: opacity and offset", () => {
    const root = frame({ motion: { opacity: 0.5, offsetPx: 7, present: true, moving: true } });
    const style = find(root, "dialog").getAttribute("style") ?? "";
    expect(style).toContain("--popup-opacity: 0.5");
    expect(style).toContain("translateY(7px)");
  });

  it("brackets the side and orb windows, not the centre one", () => {
    expect(frame({ placement: "side" }).querySelector("dialog.frame-window.bracketed")).not.toBeNull();
    expect(frame({ placement: "orb" }).querySelector("dialog.frame-window.bracketed")).not.toBeNull();
    expect(frame({ placement: "center" }).querySelector("dialog.bracketed")).toBeNull();
  });

  it("puts the close button and the privacy line in its aside panel, at the center", () => {
    const root = frame({
      placement: "center",
      privacy: "La requête est partie.",
      aside: { title: "Sources", subtitle: "Recherche : x", content: text("liste") },
    });
    const dialog = find<HTMLDialogElement>(root, "dialog");
    expect(dialog.classList.contains("split")).toBe(true);
    const aside = find(root, "section.aside");
    expect(aside.getAttribute("aria-labelledby")).toBe(find(aside, "h3").id);
    expect(find(aside, "h3").textContent).toBe("Sources");
    expect(find(aside, "button.close")).toBeTruthy();
    expect(aside.lastElementChild?.textContent).toBe("La requête est partie.");
    expect(dialog.getAttribute("aria-describedby")).toBe(aside.lastElementChild?.id);
    expect(find(root, "section.main h2").textContent).toBe("Jarvis a modifié jest.config.js");
    expect(root.querySelectorAll("button.close")).toHaveLength(1);
  });

  it("ignores an aside away from the center", () => {
    const root = frame({ placement: "orb", aside: { title: "Sources", content: text("liste") } });
    expect(root.querySelector("section.aside")).toBeNull();
    expect(find(root, "dialog").classList.contains("split")).toBe(false);
  });
});
