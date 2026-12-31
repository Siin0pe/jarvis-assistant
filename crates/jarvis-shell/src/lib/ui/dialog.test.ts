// @vitest-environment happy-dom
// The one dialog and the one window header, beyond what the popup's and the
// connection window's tests read through them.
import { flushSync } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import { cardArrives } from "../popups/card-waits";
import Dialog from "./Dialog.svelte";
import WindowHeader from "./WindowHeader.svelte";
import { find, render, text } from "./test/mount";

afterEach(() => vi.restoreAllMocks());

function press(target: EventTarget): KeyboardEvent {
  const escape = new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
  target.dispatchEvent(escape);
  return escape;
}

describe("Dialog", () => {
  it("keeps a modal's Escape from the page, even once the focus fell to the body", () => {
    const onclose = vi.fn();
    const page = vi.fn();
    render(Dialog, { modal: true, onclose, children: text("x") });
    window.addEventListener("keydown", page);
    const escape = press(document.body);
    window.removeEventListener("keydown", page);
    expect(onclose).toHaveBeenCalledTimes(1);
    expect(escape.defaultPrevented).toBe(true);
    expect(page).not.toHaveBeenCalled();
  });

  it("leaves an Escape from elsewhere to the page when it is not modal", () => {
    const onclose = vi.fn();
    render(Dialog, { onclose, children: text("x") });
    expect(press(document.body).defaultPrevented).toBe(false);
    expect(onclose).not.toHaveBeenCalled();
  });

  it("stands aside for an approval card, then is modal again", () => {
    const modal = vi.spyOn(HTMLDialogElement.prototype, "showModal");
    const beside = vi.spyOn(HTMLDialogElement.prototype, "show");
    render(Dialog, { modal: true, onclose: () => {}, children: text("x") });
    const leave = cardArrives();
    flushSync();
    expect(beside).toHaveBeenCalledTimes(1);
    leave();
    expect(modal).toHaveBeenCalledTimes(2);
  });
});

describe("WindowHeader", () => {
  it("shows the eyebrow, the title under its id and the cross", () => {
    const onclick = vi.fn();
    const root = render(WindowHeader, {
      title: "Rappels",
      titleId: "name",
      eyebrow: "Fonction",
      close: { label: "Fermer Rappels", onclick },
    });
    expect(find(root, "header .eyebrow").textContent).toBe("Fonction");
    expect(find(root, "h2#name").textContent).toBe("Rappels");
    const cross = find<HTMLButtonElement>(root, "button.close");
    expect(cross.getAttribute("aria-label")).toBe("Fermer Rappels");
    cross.click();
    expect(onclick).toHaveBeenCalledTimes(1);
  });

  it("is a part's heading one level down, with no cross when it holds none", () => {
    const root = render(WindowHeader, { title: "Sources", titleId: "part", level: 3, tone: "part" });
    expect(find(root, "h3#part").textContent).toBe("Sources");
    expect(root.querySelector("button")).toBeNull();
  });
});
