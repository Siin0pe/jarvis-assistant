// @vitest-environment happy-dom
// The full screen's panels in place, on the app's store: the reads of one
// tool in one box, a line coming in grown from nothing, and a panel that
// stays while it leaves when the next turn starts.
import { flushSync } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { loadFixture } from "../demo/fixtures";
import { ENTER, LEAVE } from "../popups/motion";
import type { EventEnvelope } from "../protocol/EventEnvelope";
import { HudStore } from "../stores/hud.svelte";
import { find, render } from "../ui/test/mount";
import { places } from "./geometry";
import Stage from "./Stage.svelte";

beforeEach(() => {
  // happy-dom has no 2D context for the central core: one that draws nothing.
  const context = new Proxy({}, { get: () => () => {}, set: () => true });
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(context as CanvasRenderingContext2D);
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "requestAnimationFrame", "cancelAnimationFrame", "performance"] });
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

/** `activity_turn` up to `atMs` after its first event, on a clock that runs with the fake timers. */
async function replayed(atMs: number) {
  const events = (await loadFixture("activity_turn")) ?? [];
  const origin = events[0].tsMs;
  const started = performance.now();
  const elapsed = () => atMs + performance.now() - started;
  const store = new HudStore({ now: () => origin + elapsed() });
  const rest: EventEnvelope[] = [];
  for (const e of events) (e.tsMs - origin <= atMs ? store.receive(e) : rest.push(e));
  /** Lets the clock and the frames run to `toMs`. */
  const runTo = (toMs: number) => {
    vi.advanceTimersByTime(Math.max(0, toMs - elapsed()));
    flushSync();
  };
  /** Runs to `toMs`, each event received at its time. */
  const advance = (toMs: number) => {
    while (rest.length > 0 && rest[0].tsMs - origin <= toMs) {
      const event = rest.shift()!;
      runTo(event.tsMs - origin);
      store.receive(event);
      flushSync();
    }
    runTo(toMs);
  };
  return { store, advance, receive: (e: EventEnvelope) => rest.push(e), origin, last: events.at(-1)!.seq };
}

const activityPanel = (root: HTMLElement) => root.querySelector<HTMLElement>(".side.right");

describe("the full screen's panels", () => {
  it("list the reads of one tool in one box, its second call growing in", async () => {
    const { store, advance } = await replayed(1_200);
    const root = render(Stage, { store, framed: true });
    advance(1_270);
    const panel = find(root, ".side.right");
    expect([...panel.querySelectorAll(".rows > li > .inner > .head .label")].map((l) => l.textContent)).toEqual([
      "État du dernier build",
      "Read a file",
    ]);
    const calls = panel.querySelectorAll<HTMLElement>(".steps > li");
    expect(calls).toHaveLength(2);
    expect(calls[1].classList).toContain("moving");
    // In place once its entrance ended; the plan of `npm test`, at 1.96 s, comes in after it.
    advance(1_261 + ENTER.durationMs + 100);
    expect(panel.querySelectorAll(".steps .moving")).toHaveLength(0);
  });

  it("keep a panel while it leaves when the next turn starts, then let it go", async () => {
    const { store, advance, receive, origin, last } = await replayed(20_000);
    const root = render(Stage, { store, framed: true });
    expect(activityPanel(root)).not.toBeNull();
    const startedAt = origin + 21_000;
    receive({ seq: last + 1, tsMs: startedAt, turnId: "turn-21", event: { type: "turn.started", lang: "fr", input: { source: "text", text: "x" } } });
    advance(21_000 + LEAVE.durationMs / 2);
    expect(activityPanel(root)).not.toBeNull();
    expect(Number(activityPanel(root)!.style.opacity)).toBeLessThan(1);
    advance(21_000 + LEAVE.durationMs + 100);
    expect(activityPanel(root)).toBeNull();
  });

  it("put the core and the panels where the screen says", async () => {
    const { store } = await replayed(20_000);
    const at = places({
      width: 1440,
      height: 900,
      minimal: false,
      bar: "left",
      card: false,
      notices: false,
      window: "none",
      activity: true,
      startHeight: 0,
      cornerHeight: 0,
      noticesHeight: 0,
      cardHeight: 0,
    });
    const root = render(Stage, { store, framed: true, at });
    // The DOM keeps six digits of a length.
    const px = (selector: string, property: "top" | "width") => parseFloat(find<HTMLElement>(root, selector).style[property]);
    expect(px(".core", "top")).toBeCloseTo(at.core.top, 2);
    expect(px(".side.right", "top")).toBeCloseTo(at.activity.top, 2);
    expect(px(".side.right", "width")).toBeCloseTo(at.activity.width, 2);
  });
});
