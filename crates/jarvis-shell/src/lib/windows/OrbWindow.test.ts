// @vitest-environment happy-dom
// The orb's right-click menu: a right click, the Menu key or
// Shift+F10 opens it, the arrows and Enter work it, Escape closes it and
// gives the focus back, and each item sends its command (or quits).
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";

import type { Send } from "../bridge/send";
import type { Event } from "../protocol/Event";
import type { ListenState } from "../protocol/ListenState";
import type { Command } from "../protocol/Command";
import { HudStore } from "../stores/hud.svelte";
import { coreTexts, texts } from "../texts";
import { find, render } from "../ui/test/mount";
import OrbWindow from "./OrbWindow.svelte";
import orbWindowSource from "./OrbWindow.svelte?raw";

/** A store listening `listen`; `null` shows it before the first event. */
function storeWith(listen: ListenState | null): HudStore {
  const store = new HudStore({ now: () => 0 });
  if (listen !== null) setListen(store, listen);
  return store;
}

/** The last `seq` given to a store, so no event is taken for a repeat. */
let lastSeq = 0;

/** The core's listening state, as its event carries it. */
function setListen(store: HudStore, listen: ListenState): void {
  lastSeq += 1;
  const event: Event = { type: "listen.state", state: listen };
  store.receive({ seq: lastSeq, tsMs: 0, turnId: null, event });
  flushSync();
}

/** Whether Jarvis answers aloud, as the core's event says. */
function setVoiceOutput(store: HudStore, enabled: boolean): void {
  lastSeq += 1;
  store.receive({ seq: lastSeq, tsMs: 0, turnId: null, event: { type: "voice.output", enabled } });
  flushSync();
}

/** Jarvis's voice playing, as the core's event says. */
function setSpeaking(store: HudStore): void {
  lastSeq += 1;
  store.receive({ seq: lastSeq, tsMs: 0, turnId: null, event: { type: "speech.state", speaking: true } });
  flushSync();
}

/** A permission card open, as the core's event says. */
function askPermission(store: HudStore): void {
  const receive = (event: Event) => {
    lastSeq += 1;
    store.receive({ seq: lastSeq, tsMs: 0, turnId: "turn-1", event });
  };
  receive({ type: "turn.started", lang: "fr", input: { source: "text", text: "Note" } });
  receive({
    type: "permission.request",
    request: {
      plan: {
        id: "plan-1",
        calls: [
          {
            call: { id: "call-1", pluginId: "x.notes", tool: "notes.add", arguments: {}, decision: null, summary: "Ajouter une note" },
            summary: "ajouter une note",
            readOnly: false,
            reason: null,
            effect: { changes: true, reversible: true, leaves: false, ask: "never" },
            needsValidation: true,
            value: null,
            folder: null,
            always: "tool",
            connection: null,
          },
        ],
        announcement: "",
        untrustedSources: [],
      },
      always: "tool",
      spokenYes: true,
      links: null,
    },
  });
  flushSync();
}

/** A `send` that accepts everything and logs the commands. */
function fakeSend(): { send: Send; sent: Command[] } {
  const sent: Command[] = [];
  const send = vi.fn(async (command: Command) => {
    sent.push(command);
    return { status: "accepted" } as const;
  });
  return { send, sent };
}

const orb = (root: HTMLElement): HTMLButtonElement => find(root, "button.orb");

/** The menu's items, in the order shown. */
function items(root: HTMLElement): HTMLButtonElement[] {
  return [...root.querySelectorAll<HTMLButtonElement>('[role="menuitem"]')];
}

/** The item whose words are `label`. */
function item(root: HTMLElement, label: string): HTMLButtonElement {
  const found = items(root).find((each) => each.textContent?.trim() === label);
  if (found === undefined) throw new Error(`no item « ${label} »`);
  return found;
}

/** A right click on the orb, returning whether the page took the event. */
function rightClick(root: HTMLElement): boolean {
  const event = new MouseEvent("contextmenu", { bubbles: true, cancelable: true });
  const taken = !orb(root).dispatchEvent(event);
  flushSync();
  return taken;
}

/** A key pressed on the focused element, once the page handled it. */
function press(key: string, extra: KeyboardEventInit = {}): KeyboardEvent {
  const event = new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...extra });
  (document.activeElement ?? document.body).dispatchEvent(event);
  flushSync();
  return event;
}

/** Focuses the orb and opens the menu with `key` (Shift+F10 when F10). */
function openWithKey(root: HTMLElement, key: string): KeyboardEvent {
  orb(root).focus();
  const event = new KeyboardEvent("keydown", {
    key,
    shiftKey: key === "F10",
    bubbles: true,
    cancelable: true,
  });
  orb(root).dispatchEvent(event);
  flushSync();
  return event;
}

/** Waits for the menu to have left, the focus back on the orb. */
async function closed(root: HTMLElement): Promise<void> {
  await vi.waitFor(() => {
    expect(root.querySelector('[role="menu"]')).toBeNull();
    expect(document.activeElement).toBe(orb(root));
  });
}

describe("the orb's menu", () => {
  it("opens on a right click, with the ARIA roles and its items", () => {
    const root = render(OrbWindow, { store: storeWith("idle"), send: fakeSend().send, onopen: () => {} });
    expect(orb(root).getAttribute("aria-haspopup")).toBe("menu");
    expect(orb(root).getAttribute("aria-expanded")).toBe("false");

    expect(rightClick(root)).toBe(true);
    expect(orb(root).getAttribute("aria-expanded")).toBe("true");
    const menu = find(root, '[role="menu"]');
    expect(menu.getAttribute("aria-label")).toBe("Menu de Jarvis");
    expect(items(root).map((each) => each.textContent?.trim())).toEqual([
      "Ouvrir Jarvis",
      "Écouter",
      "Réglages",
      "Quitter Jarvis",
    ]);
    // A context menu opens on its first item.
    expect(document.activeElement).toBe(item(root, "Ouvrir Jarvis"));
  });

  it("opens from the Menu key and Shift+F10", () => {
    const root = render(OrbWindow, { store: storeWith("idle"), send: fakeSend().send, onopen: () => {} });
    expect(openWithKey(root, "ContextMenu").defaultPrevented).toBe(true);
    expect(root.querySelector('[role="menu"]')).not.toBeNull();
    press("Escape");
    expect(openWithKey(root, "F10").defaultPrevented).toBe(true);
    expect(root.querySelector('[role="menu"]')).not.toBeNull();
  });

  it("moves with the arrows, Home and End, and Escape gives the focus back", async () => {
    const root = render(OrbWindow, { store: storeWith("idle"), send: fakeSend().send, onopen: () => {} });
    rightClick(root);

    press("ArrowDown");
    expect(document.activeElement).toBe(item(root, "Écouter"));
    press("ArrowUp");
    expect(document.activeElement).toBe(item(root, "Ouvrir Jarvis"));
    press("End");
    expect(document.activeElement).toBe(item(root, "Quitter Jarvis"));
    press("ArrowDown");
    expect(document.activeElement).toBe(item(root, "Ouvrir Jarvis"));
    press("End");
    press("Home");
    expect(document.activeElement).toBe(item(root, "Ouvrir Jarvis"));
    press("ArrowUp");
    expect(document.activeElement).toBe(item(root, "Quitter Jarvis"));

    press("Escape");
    await closed(root);
    expect(orb(root).getAttribute("aria-expanded")).toBe("false");
  });

  it("closes on Tab too, the focus back on the orb", async () => {
    const root = render(OrbWindow, { store: storeWith("idle"), send: fakeSend().send, onopen: () => {} });
    rightClick(root);
    expect(press("Tab").defaultPrevented).toBe(true);
    await closed(root);
  });

  it("opens the full screen through hud.show, and closes", async () => {
    const { send, sent } = fakeSend();
    const root = render(OrbWindow, { store: storeWith("idle"), send, onopen: () => {} });
    rightClick(root);
    item(root, "Ouvrir Jarvis").click();
    await vi.waitFor(() => expect(sent).toEqual([{ type: "hud.show", screen: "fullscreen", page: null }]));
    await closed(root);
  });

  it("opens the settings through hud.show", async () => {
    const { send, sent } = fakeSend();
    const root = render(OrbWindow, { store: storeWith("idle"), send, onopen: () => {} });
    rightClick(root);
    item(root, "Réglages").click();
    await vi.waitFor(() => expect(sent).toEqual([{ type: "hud.show", screen: "settings", page: null }]));
  });

  it("stops the voice with speech.stop, from Enter on the item", async () => {
    const { send, sent } = fakeSend();
    const store = storeWith("active");
    setSpeaking(store);
    const root = render(OrbWindow, { store, send, onopen: () => {} });
    rightClick(root);
    expect(items(root).map((each) => each.textContent?.trim())).not.toContain("Mettre l'écoute en pause");
    item(root, "Arrêter la voix").focus();
    press("Enter");
    await vi.waitFor(() => expect(sent).toEqual([{ type: "speech.stop" }]));
    await closed(root);
  });

  it("pauses an active conversation and resumes a paused one, as its words say", async () => {
    const { send, sent } = fakeSend();
    const store = storeWith("active");
    const root = render(OrbWindow, { store, send, onopen: () => {} });

    rightClick(root);
    expect(item(root, "Mettre l'écoute en pause")).toBeTruthy();
    item(root, "Mettre l'écoute en pause").click();
    await vi.waitFor(() => expect(sent).toEqual([{ type: "listen.pause" }]));

    setListen(store, "paused");
    rightClick(root);
    expect(item(root, "Reprendre l'écoute")).toBeTruthy();
    item(root, "Reprendre l'écoute").click();
    await vi.waitFor(() => expect(sent).toEqual([{ type: "listen.pause" }, { type: "listen.wake" }]));

    setListen(store, "idle");
    rightClick(root);
    expect(item(root, "Écouter")).toBeTruthy();
    item(root, "Écouter").click();
    await vi.waitFor(() =>
      expect(sent).toEqual([{ type: "listen.pause" }, { type: "listen.wake" }, { type: "listen.wake" }]),
    );
  });

  it("cuts the voice and restores it, its words following the core", async () => {
    const { send, sent } = fakeSend();
    const store = storeWith("idle");
    const root = render(OrbWindow, { store, send, onopen: () => {} });

    rightClick(root);
    // Not offered before the core said whether it answers aloud, then in its place.
    const words = () => items(root).map((each) => each.textContent?.trim());
    expect(words()).not.toContain("Couper le son");
    setVoiceOutput(store, true);
    expect(words().slice(1, 4)).toEqual(["Écouter", "Couper le son", "Réglages"]);
    item(root, "Couper le son").click();
    await vi.waitFor(() => expect(sent).toEqual([{ type: "voice.output", enabled: false }]));
    await closed(root);
    // Accepted, but the core has not said it changed: the words stay.
    rightClick(root);
    expect(item(root, "Couper le son")).toBeTruthy();

    setVoiceOutput(store, false);
    item(root, "Rétablir le son").click();
    await vi.waitFor(() => expect(sent.at(-1)).toEqual({ type: "voice.output", enabled: true }));
  });

  it("quits Jarvis through the tray's exit, sending no command", async () => {
    const { send, sent } = fakeSend();
    const quit = vi.fn(async () => {});
    const root = render(OrbWindow, { store: storeWith("idle"), send, onopen: () => {}, quit });
    rightClick(root);
    item(root, "Quitter Jarvis").click();
    await vi.waitFor(() => expect(quit).toHaveBeenCalledOnce());
    expect(sent).toEqual([]);
    await closed(root);
  });

  it("closes on a click outside it, and the orb's click then opens the full screen", async () => {
    const onopen = vi.fn();
    const root = render(OrbWindow, { store: storeWith("idle"), send: fakeSend().send, onopen });
    rightClick(root);
    document.body.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true }));
    flushSync();
    await closed(root);
    orb(root).click();
    expect(onopen).toHaveBeenCalledOnce();
  });

  it("closes when the window loses the focus, as for a press on the desktop", async () => {
    const root = render(OrbWindow, { store: storeWith("idle"), send: fakeSend().send, onopen: () => {} });
    rightClick(root);
    window.dispatchEvent(new FocusEvent("blur"));
    flushSync();
    await closed(root);
  });

  it("stays open on a press on one of its items, so that the click chooses it", () => {
    const root = render(OrbWindow, { store: storeWith("idle"), send: fakeSend().send, onopen: () => {} });
    rightClick(root);
    item(root, "Réglages").dispatchEvent(new MouseEvent("pointerdown", { bubbles: true }));
    flushSync();
    expect(root.querySelector('[role="menu"]')).not.toBeNull();
  });

  it("only closes on a click on the orb while open", async () => {
    const onopen = vi.fn();
    const root = render(OrbWindow, { store: storeWith("idle"), send: fakeSend().send, onopen });
    rightClick(root);
    orb(root).click();
    flushSync();
    await closed(root);
    expect(onopen).not.toHaveBeenCalled();
  });

  it("never shows the webview's own menu over its menu", () => {
    const root = render(OrbWindow, { store: storeWith("idle"), send: fakeSend().send, onopen: () => {} });
    rightClick(root);
    const event = new MouseEvent("contextmenu", { bubbles: true, cancelable: true });
    item(root, "Réglages").dispatchEvent(event);
    expect(event.defaultPrevented).toBe(true);
  });

  it("does what the item said when chosen, whatever the state becomes meanwhile", async () => {
    const { send, sent } = fakeSend();
    const store = storeWith("active");
    const root = render(OrbWindow, { store, send, onopen: () => {} });
    rightClick(root);
    item(root, "Mettre l'écoute en pause").click();
    setListen(store, "paused");
    await vi.waitFor(() => expect(sent).toEqual([{ type: "listen.pause" }]));
  });

  it("shows a broken event feed as the main window does", () => {
    const ok = render(OrbWindow, { store: storeWith("idle"), send: fakeSend().send, onopen: () => {} });
    expect(ok.querySelector('[role="alert"]')).toBeNull();
    const failing = render(OrbWindow, {
      store: storeWith("idle"),
      send: fakeSend().send,
      onopen: () => {},
      feedFailed: true,
    });
    expect(find(failing, '[role="alert"]').textContent).toBe(texts.bridge.feedFailed);
  });

  it("still offers stop while a card's question is read aloud", () => {
    const store = storeWith("active");
    setSpeaking(store);
    askPermission(store);
    const root = render(OrbWindow, { store, send: fakeSend().send, onopen: () => {} });
    rightClick(root);
    expect(items(root).map((each) => each.textContent?.trim())).toContain("Arrêter la voix");
  });

  it("keeps the focus in the menu when Jarvis stops speaking", () => {
    const store = storeWith("active");
    setSpeaking(store);
    const root = render(OrbWindow, { store, send: fakeSend().send, onopen: () => {} });
    rightClick(root);
    item(root, "Arrêter la voix").focus();
    lastSeq += 1;
    store.receive({ seq: lastSeq, tsMs: 0, turnId: null, event: { type: "speech.state", speaking: false } });
    flushSync();
    expect(document.activeElement).toBe(item(root, "Mettre l'écoute en pause"));
  });

  it("bounds what it shows by the screen it is on, read again at a resize", () => {
    const root = render(OrbWindow, { store: storeWith("idle"), send: fakeSend().send, onopen: () => {} });
    const height = vi.spyOn(window.screen, "availHeight", "get").mockReturnValue(700);
    window.dispatchEvent(new Event("resize"));
    flushSync();
    expect(find(root, ".content").style.getPropertyValue("--room")).toBe("700px");
    height.mockRestore();
  });

  it("keeps the empty notices live region in the accessibility tree", () => {
    const rule = /\.above:not\(:has\(:global\(p\), :global\(button\)\)\)\s*\{([^}]*)\}/.exec(orbWindowSource)?.[1];
    expect(rule).toContain("position: absolute");
    expect(rule).not.toContain("display: none");
  });

  it("lets the menu scroll over a card, so a low screen keeps the orb uncovered", () => {
    const rule = /\.above:has\(:global\(\[data-approval-card\]\)\) > \.menu-root\s*\{([^}]*)\}/.exec(orbWindowSource)?.[1];
    expect(rule).toContain("min-height: 0");
    expect(rule).toContain("overflow-y: auto");
  });

  it("writes the state left of the orb, and nothing at rest", () => {
    const store = storeWith("idle");
    const root = render(OrbWindow, { store, send: fakeSend().send, onopen: () => {} });
    expect(root.querySelector(".pill")).toBeNull();
    setListen(store, "active");
    expect(find(root, ".pill").textContent).toBe(coreTexts.listening.title);
    setListen(store, "paused");
    expect(find(root, ".pill").textContent).toBe(coreTexts.paused.title);
  });

  it("says why an item did nothing, until the next press", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    const lost = async () => {
      throw new Error("gone");
    };
    const cases: [string, Send, string][] = [
      [
        "Réglages",
        async () => ({ status: "rejected", error: { code: "unavailable", command: "hud.show" } }),
        "Jarvis n'a pas pu le faire. Réessaie dans un instant.",
      ],
      [
        "Écouter",
        async () => ({ status: "rejected", error: { code: "microphone_closed", mode: "muted" } }),
        "Mon micro n'écoute pas : change-le en plein écran.",
      ],
      ["Réglages", lost, "Jarvis ne répond pas : rien n'a changé."],
      ["Quitter Jarvis", fakeSend().send, "Jarvis ne répond pas : rien n'a changé."],
    ];
    for (const [label, send, words] of cases) {
      const root = render(OrbWindow, { store: storeWith("idle"), send, onopen: () => {}, quit: lost });
      rightClick(root);
      item(root, label).click();
      await vi.waitFor(() => expect(root.querySelector('[role="alert"]')?.textContent).toBe(words));
      document.body.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true }));
      flushSync();
      expect(root.querySelector('[role="alert"]')).toBeNull();
    }
    vi.restoreAllMocks();
  });
});
