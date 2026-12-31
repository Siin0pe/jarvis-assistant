// @vitest-environment happy-dom
// A plugin's page in its frame: the frame shows once the page took the
// HUD's look, which it gets with the frame's colour scheme, and the HUD
// opens a place a page asks for only after a click in the page.
import { flushSync } from "svelte";
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";
import type { PluginInfo } from "../protocol/PluginInfo";
import { find, render } from "../ui/test/mount";
import PluginFrame from "./PluginFrame.svelte";

const REMINDERS = {
  manifest: {
    plugin: { id: "jarvis.reminders", name: { en: "Rappels" } },
    engine: { tools: [] },
    front: { window: { page: "window/index.html" } },
  },
  state: { status: "running" },
} as unknown as PluginInfo;

type HappyDomWindow = Window & {
  happyDOM?: { settings: { disableIframePageLoading: boolean; enableIframePageLoading: boolean } };
};

// happy-dom logs a NotSupportedError for every iframe with a `src` unless
// iframe loading is enabled; allowing `about:blank` keeps the test silent
// without making network requests (`host.test.ts` checks the real URL).
let prevIframeLoading: { disable: boolean; enable: boolean } | null = null;
beforeAll(() => {
  const settings = (window as HappyDomWindow).happyDOM?.settings;
  if (!settings) return;
  prevIframeLoading = { disable: settings.disableIframePageLoading, enable: settings.enableIframePageLoading };
  settings.disableIframePageLoading = false;
  settings.enableIframePageLoading = true;
});
afterAll(() => {
  const settings = (window as HappyDomWindow).happyDOM?.settings;
  if (!settings || !prevIframeLoading) return;
  settings.disableIframePageLoading = prevIframeLoading.disable;
  settings.enableIframePageLoading = prevIframeLoading.enable;
});

function frame(onopen: (place: string) => void = () => {}): HTMLIFrameElement {
  const root = render(PluginFrame, {
    onopen,
    plugin: REMINDERS,
    send: () => Promise.reject(new Error("no core")),
    listen: () => () => {},
    lang: "fr",
    appearance: "light",
    page: () => "about:blank",
  });
  return find<HTMLIFrameElement>(root, "iframe");
}

describe("PluginFrame", () => {
  it("sends the page the frame's colour scheme and the sheet, and shows it once the page is ready, loading until then", () => {
    const iframe = frame();
    iframe.style.setProperty("color-scheme", "light");
    // happy-dom loads no frame: the page's window is a stand-in that keeps what it is told.
    const post = vi.fn();
    const page = { postMessage: post } as unknown as Window;
    Object.defineProperty(iframe, "contentWindow", { value: page });
    iframe.dispatchEvent(new Event("load"));
    flushSync();
    const hello = post.mock.calls[0][0] as { type: string; colorScheme: string; style: string };
    expect(hello.type).toBe("hello");
    expect(hello.colorScheme).toBe("light");
    expect(hello.style).toContain("button");
    expect(iframe.classList).not.toContain("ready");
    expect(iframe.getAttribute("aria-busy")).toBe("true");
    // A message from elsewhere does not show it.
    window.dispatchEvent(new MessageEvent("message", { source: window, origin: "null", data: { type: "ready" } }));
    flushSync();
    expect(iframe.classList).not.toContain("ready");
    window.dispatchEvent(new MessageEvent("message", { source: page, origin: "null", data: { type: "ready" } }));
    flushSync();
    expect(iframe.classList).toContain("ready");
    expect(iframe.hasAttribute("aria-busy")).toBe(false);
  });

  it("sends the tokens alone when the window is resized, so the page draws nothing again", () => {
    const iframe = frame();
    const post = vi.fn();
    Object.defineProperty(iframe, "contentWindow", { value: { postMessage: post } as unknown as Window });
    window.dispatchEvent(new Event("resize"));
    expect(post).not.toHaveBeenCalled();
    iframe.dispatchEvent(new Event("load"));
    flushSync();
    post.mockClear();
    window.dispatchEvent(new Event("resize"));
    expect(post.mock.calls.map(([message]) => (message as { type: string }).type)).toEqual(["theme"]);
  });

  it("opens the place a page asks for only while its frame has the focus", () => {
    const onopen = vi.fn();
    const iframe = frame(onopen);
    const page = { postMessage: vi.fn() } as unknown as Window;
    Object.defineProperty(iframe, "contentWindow", { value: page });
    const ask = (data: unknown) => window.dispatchEvent(new MessageEvent("message", { source: page, origin: "null", data }));
    ask({ type: "open", place: "privacy" });
    expect(onopen).not.toHaveBeenCalled();
    iframe.tabIndex = 0;
    iframe.focus();
    expect(document.activeElement).toBe(iframe);
    ask({ type: "open", place: "models" });
    expect(onopen).not.toHaveBeenCalled();
    ask({ type: "open", place: "privacy" });
    expect(onopen).toHaveBeenCalledWith("privacy");
    // From elsewhere, never.
    window.dispatchEvent(new MessageEvent("message", { source: window, origin: "null", data: { type: "open", place: "privacy" } }));
    expect(onopen).toHaveBeenCalledTimes(1);
  });
});
