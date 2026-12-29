// @vitest-environment happy-dom
// The full screen's recent exchanges zone (JAR-571): 1-minute idle fade on
// the store's clock, hover and focus recall, priority of confirmation card,
// notices and Activity, narrow-screen opaque recall, plain text only, and
// reduced motion without fade.
import { flushSync } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Exchange } from "../../protocol/Exchange";
import { find, render } from "../../ui/test/mount";
import RecentExchanges from "./RecentExchanges.svelte";
import source from "./RecentExchanges.svelte?raw";
import { IDLE_HIDE_MS } from "./visibility";

const SAMPLE: Exchange[] = [
  { turnId: "t1", request: "Quelle heure est-il ?", answer: "Il est **9 h 30**.", lang: "fr" },
  { turnId: "t2", request: "Météo <b>Lyon</b> ?", answer: "Ciel dégagé, 14 degrés.", lang: "fr" },
];

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "performance"] });
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

function fakeClock(origin = 10_000) {
  const started = performance.now();
  return { now: () => origin + performance.now() - started };
}

describe("RecentExchanges", () => {
  it("exchanges_fade_after_a_minute", () => {
    const clock = fakeClock(10_000);
    const root = render(RecentExchanges, {
      exchanges: SAMPLE,
      currentTurnId: null,
      active: false,
      lastActivityAtMs: 10_000,
      clock,
      topPx: 196,
      maxHeightPx: 360,
      onhistory: () => {},
    });

    const panel = find(root, ".panel");
    expect(panel.classList.contains("faded")).toBe(false);
    expect(panel.getAttribute("aria-hidden")).toBe("false");

    // 1 ms before the minute: still visible.
    vi.advanceTimersByTime(IDLE_HIDE_MS - 1);
    flushSync();
    expect(panel.classList.contains("faded")).toBe(false);

    // At 1 minute: faded out, handle remains present and focusable.
    vi.advanceTimersByTime(1);
    flushSync();
    expect(panel.classList.contains("faded")).toBe(true);
    expect(panel.getAttribute("aria-hidden")).toBe("true");
    const handle = find<HTMLButtonElement>(root, "button.handle");
    expect(handle.textContent?.trim()).toBe("Derniers échanges");
    expect(handle.getAttribute("aria-expanded")).toBe("false");
  });

  it("hover_and_focus_bring_them_back", () => {
    const clock = fakeClock(10_000);
    const onhistory = vi.fn();
    const root = render(RecentExchanges, {
      exchanges: SAMPLE,
      currentTurnId: null,
      active: false,
      lastActivityAtMs: 10_000,
      clock,
      topPx: 196,
      maxHeightPx: 360,
      onhistory,
    });

    vi.advanceTimersByTime(IDLE_HIDE_MS);
    flushSync();
    const zone = find(root, "aside.exchanges");
    const panel = find(root, ".panel");
    const handle = find<HTMLButtonElement>(root, "button.handle");
    expect(panel.classList.contains("faded")).toBe(true);

    // Hover recalls the list; leaving hides it again.
    zone.dispatchEvent(new MouseEvent("mouseenter"));
    flushSync();
    expect(panel.classList.contains("faded")).toBe(false);
    expect(handle.getAttribute("aria-expanded")).toBe("true");

    zone.dispatchEvent(new MouseEvent("mouseleave"));
    flushSync();
    expect(panel.classList.contains("faded")).toBe(true);

    // Keyboard focus recalls the list and unlocks « Tout l'historique ».
    handle.dispatchEvent(new FocusEvent("focusin", { bubbles: true }));
    flushSync();
    expect(panel.classList.contains("faded")).toBe(false);
    const historyBtn = find<HTMLButtonElement>(root, "button.history");
    expect(historyBtn.tabIndex).toBe(0);
    historyBtn.click();
    expect(onhistory).toHaveBeenCalledOnce();

    // Moving focus outside the zone lets it fade back.
    handle.dispatchEvent(new FocusEvent("focusout", { bubbles: true, relatedTarget: document.body }));
    flushSync();
    expect(panel.classList.contains("faded")).toBe(true);
  });

  it("a_card_or_a_notice_hides_them", () => {
    const clock = fakeClock(10_000);
    const root = render(RecentExchanges, {
      exchanges: SAMPLE,
      currentTurnId: null,
      active: false,
      lastActivityAtMs: 10_000,
      clock,
      blocked: true,
      topPx: 196,
      maxHeightPx: 360,
      onhistory: () => {},
    });
    expect(root.querySelector("aside.exchanges")).toBeNull();
  });

  it("replaces Activity only on hover or focus, and uses an opaque ground when narrow", () => {
    const clock = fakeClock(10_000);
    const onrecall = vi.fn();
    const root = render(RecentExchanges, {
      exchanges: SAMPLE,
      currentTurnId: null,
      active: false,
      lastActivityAtMs: 10_000,
      clock,
      activityShown: true,
      topPx: 196,
      maxHeightPx: 360,
      onhistory: () => {},
      onrecall,
    });
    const zone = find(root, "aside.exchanges");
    const panel = find(root, ".panel");
    expect(panel.classList.contains("faded")).toBe(true);
    expect(onrecall).toHaveBeenLastCalledWith(false);

    zone.dispatchEvent(new MouseEvent("mouseenter"));
    flushSync();
    expect(panel.classList.contains("faded")).toBe(false);
    expect(panel.classList.contains("opaque")).toBe(true);
    expect(onrecall).toHaveBeenLastCalledWith(true);

    // Narrow screen (< 1,152 px): hidden alone, opaque on recall.
    const narrowRoot = render(RecentExchanges, {
      exchanges: SAMPLE,
      currentTurnId: null,
      active: false,
      lastActivityAtMs: 10_000,
      clock,
      narrow: true,
      topPx: 196,
      maxHeightPx: 360,
      onhistory: () => {},
    });
    const narrowPanel = find(narrowRoot, ".panel");
    expect(narrowPanel.classList.contains("faded")).toBe(true);
    expect(narrowPanel.classList.contains("opaque")).toBe(true);
  });

  it("renders plain text only, strips Markdown marks, and excludes the bottom turn", () => {
    const clock = fakeClock(10_000);
    const root = render(RecentExchanges, {
      exchanges: SAMPLE,
      currentTurnId: "t1",
      active: false,
      lastActivityAtMs: 10_000,
      clock,
      topPx: 196,
      maxHeightPx: 360,
      onhistory: () => {},
    });
    const items = root.querySelectorAll("li.item");
    expect(items).toHaveLength(1);
    expect(items[0].querySelector("b")).toBeNull();
    expect(items[0].querySelector(".request")?.textContent).toBe("Météo <b>Lyon</b> ?");

    // Markdown marks are stripped from the answer.
    const all = render(RecentExchanges, {
      exchanges: SAMPLE,
      currentTurnId: null,
      active: false,
      lastActivityAtMs: 10_000,
      clock,
      topPx: 196,
      maxHeightPx: 360,
      onhistory: () => {},
    });
    expect(all.querySelectorAll(".answer")[0]?.textContent).toBe("Il est 9 h 30.");
  });

  it("reduced_motion_has_no_fade", () => {
    const clock = fakeClock(10_000);
    const animated = render(RecentExchanges, {
      exchanges: SAMPLE,
      currentTurnId: null,
      active: false,
      lastActivityAtMs: 10_000,
      clock,
      reducedMotion: false,
      topPx: 196,
      maxHeightPx: 360,
      onhistory: () => {},
    });
    expect(find(animated, ".panel").classList.contains("still")).toBe(false);

    const still = render(RecentExchanges, {
      exchanges: SAMPLE,
      currentTurnId: null,
      active: false,
      lastActivityAtMs: 10_000,
      clock,
      reducedMotion: true,
      topPx: 196,
      maxHeightPx: 360,
      onhistory: () => {},
    });
    expect(find(still, ".panel").classList.contains("still")).toBe(true);

    // Check stylesheet: uses `--duration-word` (0.25 s), disables transition on `.still`,
    // clamps request to 1 line and answer to 2 lines, bridges the gap between handle and
    // panel for hover recall, keeps exact handle height, and uses only design tokens.
    const css = (source.match(/<style>([\s\S]*)<\/style>/)?.[1] ?? "").replace(/\/\*[\s\S]*?\*\//g, "");
    expect(css).toContain("var(--duration-word)");
    expect(css).toMatch(/\.panel\.still[\s\S]*?transition:\s*none/);
    expect(css).toMatch(/\.exchanges\.still\s+\.handle[\s\S]*?transition:\s*none/);
    expect(css).toMatch(/\.handle\s*\{[^}]*height:\s*var\(--handle-height\)/);
    expect(css).toMatch(/\.panel::before\s*\{[^}]*bottom:\s*100%[^}]*height:\s*var\(--handle-gap\)/);
    expect(css).toMatch(/\.request\s*\{[^}]*white-space:\s*nowrap/);
    expect(css).toMatch(/\.answer\s*\{[^}]*-webkit-line-clamp:\s*2/);
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|rgba?\(|hsla?\(|color-mix\(/i);
    expect(css).not.toMatch(/clip-path/);
  });
});
