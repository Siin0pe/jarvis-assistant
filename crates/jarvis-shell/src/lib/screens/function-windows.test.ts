// @vitest-environment happy-dom
// The functions' windows over the full screen, on the plugins the core
// lists: the bar on the side the settings say, following each function
// with a window turned on or off, a window opened from its
// icon and closed by its cross or Escape with the focus back on the icon,
// moved with the mouse or the arrows, opened again in its place, as high as
// its page's content, and a page's button that opens « Confidentialité ».
import { flushSync } from "svelte";
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import { systemClock } from "../clock";
import { Navigator } from "../nav/navigator.svelte";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { Event } from "../protocol/Event";
import type { FunctionBar } from "../protocol/FunctionBar";
import list from "../protocol/fixtures/outcomes/plugin.list.json";
import { HudStore } from "../stores/hud.svelte";
import { settings } from "../stores/test/settings";
import { find, render } from "../ui/test/mount";
import Fullscreen from "./Fullscreen.svelte";
import SOURCE from "./Fullscreen.svelte?raw";

type HappyDomWindow = Window & {
  happyDOM?: { settings: { disableIframePageLoading: boolean; enableIframePageLoading: boolean } };
};

// happy-dom lays nothing out: the full screen takes the reference
// machine's 1440 × 900. Allowing `about:blank` iframes avoids happy-dom's
// `NotSupportedError` stderr noise without making network requests.
const sizes = { clientWidth: 1440, clientHeight: 900 };
let prevIframeLoading: { disable: boolean; enable: boolean } | null = null;
beforeAll(() => {
  for (const [name, value] of Object.entries(sizes)) {
    Object.defineProperty(HTMLElement.prototype, name, { configurable: true, get: () => value });
  }
  // A window is drawn 300 high: a move needs its height.
  Object.defineProperty(HTMLDivElement.prototype, "offsetHeight", {
    configurable: true,
    get(this: HTMLDivElement) {
      return this.getAttribute("role") === "dialog" ? 300 : 0;
    },
  });
  const settings = (window as HappyDomWindow).happyDOM?.settings;
  if (!settings) return;
  prevIframeLoading = { disable: settings.disableIframePageLoading, enable: settings.enableIframePageLoading };
  settings.disableIframePageLoading = false;
  settings.enableIframePageLoading = true;
});
afterAll(() => {
  for (const name of Object.keys(sizes)) Reflect.deleteProperty(HTMLElement.prototype, name);
  Reflect.deleteProperty(HTMLDivElement.prototype, "offsetHeight");
  const settings = (window as HappyDomWindow).happyDOM?.settings;
  if (!settings || !prevIframeLoading) return;
  settings.disableIframePageLoading = prevIframeLoading.disable;
  settings.enableIframePageLoading = prevIframeLoading.enable;
});

async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

/** The full screen on a core that lists Rust's built-in plugins, the bar on `side`, the pages served at `page`. */
async function mount(side: FunctionBar = "left", page: () => string | null = () => null) {
  const store = new HudStore(systemClock);
  store.state.settings = settings({ functionBar: side });
  const send = vi.fn<Send>(async (command) =>
    command.type === "plugin.list"
      ? (structuredClone(list) as CommandOutcome)
      : { status: "rejected", error: { code: "unavailable", command: command.type } },
  );
  const nav = new Navigator({ reduce: vi.fn(async () => {}), restore: vi.fn(async () => {}), reduced: async () => false });
  const root = render(Fullscreen, { nav, store, send, page });
  await settle();
  return { root, store, nav };
}

function names(root: HTMLElement): (string | null)[] {
  return [...root.querySelectorAll(".bar button")].map((b) => b.getAttribute("aria-label"));
}

function publish(store: HudStore, event: Event): void {
  const seq = (store.state.seq ?? 0) + 1;
  store.receive({ seq, tsMs: seq, turnId: null, event });
  flushSync();
}

function icon(root: HTMLElement): HTMLButtonElement {
  return find<HTMLButtonElement>(root, '.bar [data-plugin="jarvis.reminders"]');
}

/** Sends the HUD a message as `frame`'s page, once the frame holds the focus. */
function fromPage(frame: HTMLIFrameElement): (data: unknown) => void {
  const page = { postMessage: vi.fn() } as unknown as Window;
  Object.defineProperty(frame, "contentWindow", { value: page });
  frame.tabIndex = 0;
  frame.focus();
  return (data) => {
    window.dispatchEvent(new MessageEvent("message", { source: page, origin: "null", data }));
    flushSync();
  };
}

function windowOf(root: HTMLElement): HTMLElement | null {
  return root.querySelector<HTMLElement>("[role=dialog]");
}

function corner(element: HTMLElement): { x: number; y: number } {
  return { x: parseFloat(element.style.left), y: parseFloat(element.style.top) };
}

describe("the bar of functions", () => {
  it("shows an icon for each function on that has a window, on the side the settings say", async () => {
    for (const side of ["left", "top", "right"] as const) {
      const { root } = await mount(side);
      expect(find(root, ".side").classList.contains(side)).toBe(true);
      expect(names(root)).toEqual(["Fichiers et écran", "Rappels", "Modèles de mails", "Mes notes"]);
      document.body.innerHTML = "";
    }
  });

  it("follows `plugin.state` without reading the list again: an icon comes with a function turned on and goes with it", async () => {
    const { root, store } = await mount();
    publish(store, { type: "plugin.state", pluginId: "jarvis.reminders", state: { status: "disabled" } });
    expect(names(root)).toEqual(["Fichiers et écran", "Modèles de mails", "Mes notes"]);
    publish(store, { type: "plugin.state", pluginId: "jarvis.reminders", state: { status: "starting" } });
    expect(names(root)).toEqual(["Fichiers et écran", "Rappels", "Modèles de mails", "Mes notes"]);
  });

  it("adds no icon for a function without a window turned on", async () => {
    const { root, store } = await mount();
    publish(store, { type: "plugin.state", pluginId: "jarvis.office", state: { status: "disabled" } });
    publish(store, { type: "plugin.state", pluginId: "jarvis.office", state: { status: "starting" } });
    expect(names(root)).toEqual(["Fichiers et écran", "Rappels", "Modèles de mails", "Mes notes"]);
  });

  it("shows no bar once no function with a window is on", async () => {
    const { root, store } = await mount();
    for (const pluginId of ["jarvis.files", "jarvis.reminders", "jarvis.mail_templates", "jarvis.notes"]) {
      publish(store, { type: "plugin.state", pluginId, state: { status: "disabled" } });
    }
    expect(root.querySelector(".bar")).toBeNull();
  });
});

describe("a function's window", () => {
  it("opens « Confidentialité » on its folders when its page asks after a click in it", async () => {
    const { root, nav } = await mount("left", () => "about:blank");
    icon(root).click();
    flushSync();
    fromPage(find<HTMLIFrameElement>(windowOf(root)!, "iframe"))({ type: "open", place: "privacy" });
    expect(nav.screen).toEqual({ name: "settings", section: "privacy", folders: true });
  });

  it("opens from its icon, named by its function, and closes from its cross with the focus back on the icon", async () => {
    const { root } = await mount();
    icon(root).click();
    flushSync();
    const opened = windowOf(root);
    expect(opened).not.toBeNull();
    expect(find(opened!, "h2").textContent).toBe("Rappels");
    expect(icon(root).getAttribute("aria-pressed")).toBe("true");

    find<HTMLButtonElement>(opened!, ".close").click();
    flushSync();
    expect(windowOf(root)).toBeNull();
    expect(document.activeElement).toBe(icon(root));
  });

  it("closes on Escape before the full screen hears it", async () => {
    const { root } = await mount();
    icon(root).click();
    flushSync();
    const heard = vi.fn();
    window.addEventListener("keydown", heard);
    const escape = new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
    find(windowOf(root)!, ".close").dispatchEvent(escape);
    flushSync();
    window.removeEventListener("keydown", heard);
    expect(windowOf(root)).toBeNull();
    expect(escape.defaultPrevented).toBe(true);
    expect(heard).not.toHaveBeenCalled();
  });

  it("closes from its icon too", async () => {
    const { root } = await mount();
    icon(root).click();
    flushSync();
    icon(root).click();
    flushSync();
    expect(windowOf(root)).toBeNull();
  });

  it("is as high as its page's content, never past the height it may reach", async () => {
    const { root } = await mount("left", () => "about:blank");
    icon(root).click();
    flushSync();
    const opened = windowOf(root)!;
    const reach = opened.style.maxHeight;
    // 900 high, less the bar at the bottom and the window's top.
    // happy-dom rounds `height` and not `max-height`.
    expect(parseFloat(opened.style.height)).toBeCloseTo(parseFloat(reach), 3);
    fromPage(find<HTMLIFrameElement>(opened, "iframe"))({ type: "height", height: 210 });
    expect(opened.style.height).toBe("");
    expect(opened.style.maxHeight).toBe(reach);
    expect(find(opened, ".page").style.flexBasis).toBe("210px");
  });

  it("closes on the Escape of its page, with the focus back on the icon", async () => {
    const { root } = await mount("left", () => "about:blank");
    icon(root).click();
    flushSync();
    fromPage(find<HTMLIFrameElement>(windowOf(root)!, "iframe"))({ type: "close" });
    expect(windowOf(root)).toBeNull();
    expect(document.activeElement).toBe(icon(root));
  });

  it("closes on Escape from its icon, before the full screen hears it", async () => {
    const { root } = await mount();
    icon(root).click();
    flushSync();
    const escape = new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
    icon(root).dispatchEvent(escape);
    flushSync();
    expect(windowOf(root)).toBeNull();
    expect(escape.defaultPrevented).toBe(true);
  });

  it("ignores a page that asks to close while it does not hold the focus", async () => {
    const { root } = await mount("left", () => "about:blank");
    icon(root).click();
    flushSync();
    const frame = find<HTMLIFrameElement>(windowOf(root)!, "iframe");
    const send = fromPage(frame);
    icon(root).focus();
    send({ type: "close" });
    expect(windowOf(root)).not.toBeNull();
  });

  it("closes on Escape the window that shows, not the one of a function turned off", async () => {
    const { root, store } = await mount();
    icon(root).click();
    flushSync();
    find<HTMLButtonElement>(root, '.bar [data-plugin="jarvis.notes"]').click();
    flushSync();
    publish(store, { type: "plugin.state", pluginId: "jarvis.notes", state: { status: "disabled" } });
    icon(root).dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
    flushSync();
    expect(windowOf(root)).toBeNull();
  });

  it("leaves Escape to a tooltip or a dialog that takes it first, and ignores a held key", async () => {
    const { root } = await mount();
    icon(root).click();
    flushSync();
    const press = (repeat: boolean) =>
      icon(root).dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true, repeat }));
    const layer = (event: KeyboardEvent) => event.stopPropagation();
    window.addEventListener("keydown", layer, true);
    press(false);
    window.removeEventListener("keydown", layer, true);
    press(true);
    flushSync();
    expect(windowOf(root)).not.toBeNull();
  });

  it("raises the bar over the windows while one of its tooltips shows", () => {
    expect(SOURCE).toMatch(/\.side:has\(:global\(button:focus-visible\)\) \{\s*z-index: calc\(var\(--layer-dialog\) - 1\);/);
  });

  it("stops above the bottom bar when dragged down", async () => {
    const { root } = await mount();
    icon(root).click();
    flushSync();
    const opened = windowOf(root)!;
    const foot = corner(opened).y + parseFloat(opened.style.maxHeight);
    const handle = find(opened, ".handle");
    for (let i = 0; i < 60; i += 1) {
      handle.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    }
    flushSync();
    expect(corner(opened).y + 300).toBeLessThanOrEqual(Math.ceil(foot));
  });

  it("moves with the arrows on its handle, and opens again in its place", async () => {
    const { root } = await mount();
    icon(root).click();
    flushSync();
    const before = corner(windowOf(root)!);
    const handle = find(windowOf(root)!, ".handle");
    handle.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    handle.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true }));
    flushSync();
    const after = corner(windowOf(root)!);
    expect(after).toEqual({ x: before.x + 16, y: before.y + 16 });

    find<HTMLButtonElement>(windowOf(root)!, ".close").click();
    flushSync();
    icon(root).click();
    flushSync();
    expect(corner(windowOf(root)!)).toEqual(before);
  });

  it("follows the mouse that drags its title bar, and stays where it stopped", async () => {
    const { root } = await mount();
    icon(root).click();
    flushSync();
    const before = corner(windowOf(root)!);
    const bar = find(windowOf(root)!, "header");
    bar.setPointerCapture = () => {};
    const pointer = (type: string, x: number, y: number) =>
      bar.dispatchEvent(new PointerEvent(type, { button: 0, clientX: x, clientY: y, pointerId: 1, bubbles: true }));
    pointer("pointerdown", before.x + 50, before.y + 10);
    pointer("pointermove", before.x + 90, before.y + 70);
    flushSync();
    pointer("pointerup", before.x + 90, before.y + 70);
    pointer("pointermove", before.x + 300, before.y + 300);
    flushSync();
    expect(corner(windowOf(root)!)).toEqual({ x: before.x + 40, y: before.y + 60 });
  });
});
