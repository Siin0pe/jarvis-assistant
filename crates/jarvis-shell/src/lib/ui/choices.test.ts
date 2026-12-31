// @vitest-environment happy-dom
// The list line, the grouped choice and the tabs: what a screen reader is
// told, and what the keyboard does.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import Button from "./Button.svelte";
import ListItem from "./ListItem.svelte";
import listItem from "./ListItem.svelte?raw";
import Segmented from "./Segmented.svelte";
import Row from "./Row.svelte";
import segmented from "./Segmented.svelte?raw";
import Tabs from "./Tabs.svelte";
import { find, render, text } from "./test/mount";

const OPTIONS = [
  { value: "always", label: "Toujours" },
  { value: "ask", label: "Demander" },
  { value: "never", label: "Jamais" },
];

const buttons = (root: HTMLElement) => [...root.querySelectorAll("button")];

function press(target: Element, key: string): void {
  target.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));
  flushSync();
}

describe("ListItem", () => {
  it("is a plain button that passes its announced state and its class on", () => {
    const root = render(ListItem, { class: "voice", "aria-pressed": true, children: text("Estelle") });
    const item = find<HTMLButtonElement>(root, "button.voice");
    expect([item.type, item.getAttribute("aria-pressed")]).toEqual(["button", "true"]);
  });
});

describe("Button", () => {
  it("takes a caller's class beside its own", () => {
    const button = find(render(Button, { variant: "quiet", class: "open", children: text("Écrire") }), "button");
    expect([...button.classList]).toEqual(expect.arrayContaining(["button", "quiet", "open"]));
  });
});

describe("Segmented", () => {
  it("is a named group whose held choice alone is pressed, every choice reached by Tab", () => {
    const root = render(Segmented, { options: OPTIONS, value: "ask", onchoose: vi.fn(), label: "Lire" });
    expect(find(root, '[role="group"]').getAttribute("aria-label")).toBe("Lire");
    expect(buttons(root).map((b) => b.getAttribute("aria-pressed"))).toEqual(["false", "true", "false"]);
    expect(buttons(root).map((b) => b.tabIndex)).toEqual([0, 0, 0]);
  });

  it("moves the focus with the arrows, wrapping, and chooses nothing until a press", () => {
    const onchoose = vi.fn();
    const root = render(Segmented, { options: OPTIONS, value: "always", onchoose, label: "Lire" });
    const [always, ask, never] = buttons(root);
    always.focus();
    press(always, "ArrowLeft");
    expect(document.activeElement).toBe(never);
    press(never, "ArrowRight");
    expect(document.activeElement).toBe(always);
    press(always, "End");
    expect(document.activeElement).toBe(never);
    expect(onchoose).not.toHaveBeenCalled();
    ask.click();
    expect(onchoose).toHaveBeenCalledExactlyOnceWith("ask");
  });

  it("sends nothing for the held choice, nor while disabled", () => {
    const onchoose = vi.fn();
    buttons(render(Segmented, { options: OPTIONS, value: "ask", onchoose, label: "a" }))[1].click();
    const blocked = render(Segmented, { options: OPTIONS, value: "ask", onchoose, label: "b", disabled: true });
    buttons(blocked)[0].click();
    expect(onchoose).not.toHaveBeenCalled();
    expect(buttons(blocked)[0].getAttribute("aria-disabled")).toBe("true");
  });
});

describe("Tabs", () => {
  const TABS = [
    { value: "tools", label: "Outils" },
    { value: "settings", label: "Réglages" },
  ];

  it("shows the next tab on an arrow and moves the focus to it", () => {
    const onselect = vi.fn();
    const root = render(Tabs, { tabs: TABS, selected: "tools", onselect, label: "Fonction", id: "f", panel: "f-pane" });
    const [tools, settings] = buttons(root);
    expect(buttons(root).map((b) => [b.getAttribute("aria-selected"), b.tabIndex])).toEqual([
      ["true", 0],
      ["false", -1],
    ]);
    tools.focus();
    press(tools, "ArrowLeft");
    expect(onselect).toHaveBeenCalledExactlyOnceWith("settings");
    expect(document.activeElement).toBe(settings);
    expect(settings.getAttribute("aria-controls")).toBe("f-pane");
  });
});

// happy-dom applies no component style, so these are read from the source.
describe("their style", () => {
  it("shows the held choice in a forced-colors mode", () => {
    const forced = segmented.slice(segmented.indexOf("@media (forced-colors: active)"));
    expect(forced).toMatch(/aria-pressed="true"\]\s*\{[^}]*background: Highlight;/);
  });

  it("lights no disabled line under the pointer", () => {
    expect(listItem).toContain('.list-item:hover:where(:not(:disabled, [aria-disabled="true"]))');
  });

  it("keeps the second line of the chosen function at the regular weight", () => {
    const root = render(Row, { title: "Fichiers", help: "Lit un dossier.", onchoose: vi.fn(), current: true });
    expect([...find(root, ".help").classList]).toContain("text-caption");
    expect([...find(root, ".title").classList]).toContain("weight-medium");
    expect([...find(root, ".help").classList]).not.toContain("weight-medium");
  });
});
