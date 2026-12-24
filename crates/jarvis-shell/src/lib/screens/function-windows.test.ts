// @vitest-environment happy-dom
// The functions' windows over the full screen, on the plugins the core
// lists: the bar on the side the settings say, following each function
// with a window turned on or off, a window opened from its
// icon and closed by its cross or Escape with the focus back on the icon,
// moved with the mouse or the arrows, opened again where it was left, and
// a page's button that opens « Confidentialité ».
import { flushSync } from "svelte";
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import { systemClock } from "../clock";
import { PLACES_KEY, WindowPlaces } from "../function-window/place";
import { Navigator } from "../nav/navigator.svelte";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { Event } from "../protocol/Event";
import type { FunctionBar } from "../protocol/FunctionBar";
import list from "../protocol/fixtures/outcomes/plugin.list.json";
import { HudStore } from "../stores/hud.svelte";
import { settings } from "../stores/test/settings";
import { find, render } from "../ui/test/mount";
import Fullscreen from "./Fullscreen.svelte";

/** A storage in memory, as `localStorage` behaves. */
function memory(): Storage {
  const items = new Map<string, string>();
  return {
    get length() {
      return items.size;
    },
    clear: () => items.clear(),
    getItem: (key) => items.get(key) ?? null,
    key: (index) => [...items.keys()][index] ?? null,
    removeItem: (key) => void items.delete(key),
    setItem: (key, value) => void items.set(key, value),
  };
}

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
  const settings = (window as HappyDomWindow).happyDOM?.settings;
  if (!settings) return;
  prevIframeLoading = { disable: settings.disableIframePageLoading, enable: settings.enableIframePageLoading };
  settings.disableIframePageLoading = false;
  settings.enableIframePageLoading = true;
});
afterAll(() => {
  for (const name of Object.keys(sizes)) Reflect.deleteProperty(HTMLElement.prototype, name);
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
async function mount(side: FunctionBar = "left", storage: Storage = memory(), page: () => string | null = () => null) {
  const store = new HudStore(systemClock);
  store.state.settings = settings({ functionBar: side });
  const send = vi.fn<Send>(async (command) =>
    command.type === "plugin.list"
      ? (structuredClone(list) as CommandOutcome)
      : { status: "rejected", error: { code: "unavailable", command: command.type } },
  );
  const nav = new Navigator({ reduce: vi.fn(async () => {}), restore: vi.fn(async () => {}), reduced: async () => false });
  const root = render(Fullscreen, { nav, store, send, page, places: new WindowPlaces(storage) });
  await settle();
  return { root, storage, store, nav };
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
    const { root, nav } = await mount("left", memory(), () => "about:blank");
    icon(root).click();
    flushSync();
    const frame = find<HTMLIFrameElement>(windowOf(root)!, "iframe");
    const page = { postMessage: vi.fn() } as unknown as Window;
    Object.defineProperty(frame, "contentWindow", { value: page });
    frame.tabIndex = 0;
    frame.focus();
    window.dispatchEvent(new MessageEvent("message", { source: page, origin: "null", data: { type: "open", place: "privacy" } }));
    flushSync();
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

  it("moves with the arrows on its handle, and opens again where it was left", async () => {
    const { root, storage } = await mount();
    icon(root).click();
    flushSync();
    const before = corner(windowOf(root)!);
    const handle = find(windowOf(root)!, ".handle");
    handle.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    handle.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true }));
    flushSync();
    const after = corner(windowOf(root)!);
    expect(after).toEqual({ x: before.x + 16, y: before.y + 16 });
    expect(JSON.parse(storage.getItem(PLACES_KEY) ?? "{}")).toEqual({ "jarvis.reminders": after });

    find<HTMLButtonElement>(windowOf(root)!, ".close").click();
    flushSync();
    icon(root).click();
    flushSync();
    expect(corner(windowOf(root)!)).toEqual(after);
  });

  it("follows the mouse that drags its title bar, and keeps where it stopped", async () => {
    const { root, storage } = await mount();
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
    expect(corner(windowOf(root)!)).toEqual({ x: before.x + 40, y: before.y + 60 });
    expect(storage.getItem(PLACES_KEY)).toBeNull();
    pointer("pointerup", before.x + 90, before.y + 70);
    flushSync();
    expect(JSON.parse(storage.getItem(PLACES_KEY) ?? "{}")).toEqual({
      "jarvis.reminders": { x: before.x + 40, y: before.y + 60 },
    });
  });
});
