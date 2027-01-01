// @vitest-environment happy-dom
// The orb on the app's own store: no demo fixture and no demo
// clock, the core's events through the shell's feed and the clock it sets.
// It moves from the first frame, before the core said anything, and the
// core's first message, which sets the clock to the core's time, makes no
// jump.
import { flushSync } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CoreClock, type FeedTransport, TauriSource } from "../bridge/feed";
import type { Event } from "../protocol/Event";
import type { Feed } from "../protocol/Feed";
import { HudStore } from "../stores/hud.svelte";
import { settings } from "../stores/test/settings";
import { find, render } from "../ui/test/mount";
import OrbWindow from "../windows/OrbWindow.svelte";
import { FRAME_MS } from "./motion";
import Orb from "./Orb.svelte";

/** The shell's end of the feed: sends what the test asks. */
class FakeShell implements FeedTransport {
  #onMessage: ((feed: Feed) => void) | null = null;

  async subscribe(onMessage: (feed: Feed) => void): Promise<void> {
    this.#onMessage = onMessage;
  }

  async ack(): Promise<void> {}

  send(seq: number, tsMs: number, event: Event): void {
    if (this.#onMessage === null) throw new Error("not subscribed");
    this.#onMessage({
      kind: "events",
      events: [{ seq, tsMs, turnId: null, event }],
    });
  }
}

/** The machine's time, moved by the test with the page's timers and frames. */
let machineMs = 0;

beforeEach(() => {
  machineMs = 1_000;
  vi.useFakeTimers({
    toFake: ["setTimeout", "clearTimeout", "requestAnimationFrame", "cancelAnimationFrame", "performance"],
  });
});

afterEach(() => {
  vi.useRealTimers();
});

/** A frame's interval and the repaint it may wait for. */
const REST_STEP_MS = FRAME_MS * 1.5;

/** Moves time on by `ms`: the orb draws the frames due meanwhile. */
function frame(ms = FRAME_MS): void {
  machineMs += ms;
  vi.advanceTimersByTime(ms);
  flushSync();
}

/** The app's store, fed by the fake shell, as `App.svelte` builds it. */
async function live(): Promise<{ store: HudStore; shell: FakeShell }> {
  const shell = new FakeShell();
  const clock = new CoreClock(() => machineMs);
  const store = new HudStore(clock);
  store.connect(new TauriSource(clock, (message) => expect.fail(message), shell));
  await Promise.resolve();
  return { store, shell };
}

/** The rotation of the outer ticks, in degrees. */
function ticksDeg(root: HTMLElement): number {
  const transform = find(root, "svg > g").getAttribute("transform") ?? "";
  const match = /rotate\(([-\d.e]+)/.exec(transform);
  if (match === null) throw new Error(`no rotation in ${transform}`);
  return Number(match[1]);
}

/** The opacity of the heart. */
const heart = (root: HTMLElement): number =>
  Number(find(root, "svg > circle:last-of-type").getAttribute("fill-opacity"));

describe("the orb on the app's store", () => {
  it("moves from the window's first frame, before the core said anything", async () => {
    const { store } = await live();
    const root = render(Orb, { store });
    const drawn = [ticksDeg(root)];
    // At rest, 30 frames a second, drawn on the repaints.
    for (let i = 0; i < 3; i += 1) {
      frame(REST_STEP_MS);
      drawn.push(ticksDeg(root));
    }
    expect(find(root, "svg").dataset.state).toBe("rest");
    expect(new Set(drawn).size).toBe(drawn.length);
  });

  it("makes no jump when the core's first message sets the clock to its time", async () => {
    const { store, shell } = await live();
    const root = render(Orb, { store });
    frame();
    frame();
    const before = ticksDeg(root);
    shell.send(1, 1_765_000_012_345, { type: "listen.state", state: "idle" });
    frame();
    // One frame of 33 ms turns the ticks by 0.3°; the clock's jump of the
    // core's time would turn them anywhere.
    expect(Math.abs(ticksDeg(root) - before)).toBeLessThan(0.5);
  });

  it("fades into a new state instead of jumping to its look", async () => {
    const { store, shell } = await live();
    const root = render(Orb, { store });
    frame();
    const rest = heart(root);
    // At a time the clock passed already: the fade alone is measured.
    shell.send(1, 1, { type: "listen.state", state: "active" });
    flushSync();
    expect(find(root, "svg").dataset.state).toBe("listening");
    // Rest's heart is 0.35, listening's 0.7: the first frame is still near rest.
    expect(heart(root)).toBeCloseTo(rest);
    frame(200);
    expect(heart(root)).toBeGreaterThan(rest + 0.05);
    expect(heart(root)).toBeLessThan(0.7 - 0.05);
    frame(200);
    frame(200);
    expect(heart(root)).toBeCloseTo(0.7);
  });

  it("fades on from the frame drawn when a fade is cut short", async () => {
    const { store, shell } = await live();
    const root = render(Orb, { store });
    frame();
    shell.send(1, 1, { type: "listen.state", state: "active" });
    flushSync();
    frame(200);
    const halfway = heart(root);
    shell.send(2, 2, { type: "listen.state", state: "paused" });
    flushSync();
    expect(heart(root)).toBeCloseTo(halfway);
  });

  it("stops drawing while its window is hidden", async () => {
    const { store } = await live();
    render(Orb, { store, visible: false });
    expect(vi.getTimerCount()).toBe(0);
  });

  it("stands still when the core asks for less motion, not only the system", async () => {
    const { store } = await live();
    store.state.settings = settings({ reducedMotion: true });
    render(Orb, { store });
    // No loop at all: the orb is drawn from the still frame.
    expect(vi.getTimerCount()).toBe(0);
    frame(REST_STEP_MS);
    expect(vi.getTimerCount()).toBe(0);
  });

  it("is drawn in the reduced window, which had only a still disc before", async () => {
    const { store } = await live();
    const root = render(OrbWindow, { store, onopen: () => {} });
    const before = ticksDeg(root);
    frame(REST_STEP_MS);
    expect(ticksDeg(root)).not.toBe(before);
  });
});

describe("the orb's label at rest", () => {
  it("says that the microphone does not listen by itself", () => {
    const store = new HudStore({ now: () => 0 });
    const root = render(Orb, { store });
    for (const [mode, label] of [
      ["muted", "Au repos, micro coupé"],
      ["ptt", "Au repos, appuyer pour parler"],
      ["listen", "Au repos, attend « Jarvis »"],
    ] as const) {
      store.state.voiceMode = mode;
      flushSync();
      expect(find(root, '[role="status"]').textContent).toBe(label);
    }
  });

  it("says why Jarvis cannot hear, in place of the pause it draws", () => {
    const store = new HudStore({ now: () => 0 });
    const root = render(Orb, { store });
    for (const [voice, label] of [
      [{ state: "no_device" }, "Aucun micro"],
      [{ state: "failed", reason: "gave up" }, "Voix indisponible"],
    ] as const) {
      store.state.voice = voice;
      flushSync();
      expect(find(root, '[role="status"]').textContent).toBe(label);
    }
  });
});
