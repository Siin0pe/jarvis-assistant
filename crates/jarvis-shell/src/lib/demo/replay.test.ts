import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { EventEnvelope } from "../protocol/EventEnvelope";
import { HudStore } from "../stores/hud.svelte";
import { fixtureNames, loadFixture } from "./fixtures";
import { parseDemoParams } from "./params";
import { ReplayClock, ReplaySource, type Timers } from "./replay";

/** Timers on vitest's fake clock. */
const fakeTimers: Timers = {
  now: () => Date.now(),
  setTimeout: (run, ms) => setTimeout(run, ms),
  clearTimeout: (id) => clearTimeout(id),
};

function envelope(seq: number, tsMs: number): EventEnvelope {
  return { seq, tsMs, turnId: null, event: { type: "speech.state", speaking: seq % 2 === 1 } };
}

const events = [envelope(1, 10_000), envelope(2, 10_000), envelope(3, 10_400), envelope(4, 11_000)];

describe("replay", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("sends each event when the clock reaches its timestamp", () => {
    const clock = new ReplayClock(10_000, null, 1, fakeTimers);
    const seen: number[] = [];
    new ReplaySource(events, clock, fakeTimers).start((e) => seen.push(e.seq));
    expect(seen).toEqual([1, 2]);
    vi.advanceTimersByTime(399);
    expect(seen).toEqual([1, 2]);
    vi.advanceTimersByTime(1);
    expect(seen).toEqual([1, 2, 3]);
    vi.advanceTimersByTime(600);
    expect(seen).toEqual([1, 2, 3, 4]);
    expect(clock.now()).toBe(11_000);
  });

  it("plays faster at a higher speed", () => {
    const clock = new ReplayClock(10_000, null, 2, fakeTimers);
    const seen: number[] = [];
    new ReplaySource(events, clock, fakeTimers).start((e) => seen.push(e.seq));
    vi.advanceTimersByTime(200);
    expect(seen).toEqual([1, 2, 3]);
    expect(clock.now()).toBe(10_400);
    vi.advanceTimersByTime(300);
    expect(seen).toEqual([1, 2, 3, 4]);
  });

  it("stops the clock at t and sends only what came before, with no timer left", () => {
    const clock = new ReplayClock(10_000, 400, 1, fakeTimers);
    const seen: number[] = [];
    new ReplaySource(events, clock, fakeTimers).start((e) => seen.push(e.seq));
    expect(seen).toEqual([1, 2, 3]);
    expect(vi.getTimerCount()).toBe(0);
    vi.advanceTimersByTime(10_000);
    expect(seen).toEqual([1, 2, 3]);
    expect(clock.now()).toBe(10_400);
  });

  it("sends nothing more once stopped", () => {
    const clock = new ReplayClock(10_000, null, 1, fakeTimers);
    const seen: number[] = [];
    const stop = new ReplaySource(events, clock, fakeTimers).start((e) => seen.push(e.seq));
    stop();
    vi.advanceTimersByTime(10_000);
    expect(seen).toEqual([1, 2]);
    expect(vi.getTimerCount()).toBe(0);
  });

  it("feeds the store through its source", async () => {
    const fixture = await loadFixture("thinking");
    if (fixture === null) throw new Error("no thinking fixture");
    const clock = new ReplayClock(fixture[0].tsMs, null, 1, fakeTimers);
    const store = new HudStore(clock);
    store.connect(new ReplaySource(fixture, clock, fakeTimers));
    expect(store.state.turn).toBeNull();
    vi.advanceTimersByTime(300);
    expect(store.state.turn?.working).toBe(false);
    vi.advanceTimersByTime(1_500);
    expect(store.state.turn?.working).toBe(true);
    expect(store.clock.now()).toBe(fixture[0].tsMs + 1_800);
  });
});

describe("fixtures", () => {
  it("has one stream per state the mockups show", () => {
    expect(fixtureNames()).toEqual(
      expect.arrayContaining([
        "rest",
        "paused",
        "listening",
        "thinking",
        "speaking",
        "permission_ask",
        "tool_turn",
        "telemetry",
        "reminder_notice",
      ]),
    );
  });

  it("knows no fixture under another name", async () => {
    expect(await loadFixture("nothing_like_this")).toBeNull();
  });
});

describe("demo parameters", () => {
  it("reads the name, the instant and the speed", () => {
    expect(parseDemoParams("?demo=speaking&t=1500&speed=0.5")).toEqual({
      name: "speaking",
      atMs: 1_500,
      speed: 0.5,
      asText: false,
      stream: null,
      size: null,
      sources: false,
    });
    expect(parseDemoParams("?demo=rest")).toEqual({
      name: "rest",
      atMs: null,
      speed: 1,
      asText: false,
      stream: null,
      size: null,
      sources: false,
    });
    expect(parseDemoParams("?demo=rest&state")?.asText).toBe(true);
    expect(parseDemoParams("?demo=rest&sources")?.sources).toBe(true);
  });

  it("reads a page's stream and size", () => {
    expect(parseDemoParams("?demo=orb&stream=listening&size=80")).toMatchObject({ stream: "listening", size: 80 });
  });

  it("is off without demo", () => {
    expect(parseDemoParams("?t=10")).toBeNull();
  });

  it("refuses a value it cannot honour rather than replay another instant", () => {
    expect(() => parseDemoParams("?demo=rest&t=")).toThrow(/t=/);
    expect(() => parseDemoParams("?demo=rest&t=-5")).toThrow(/t=/);
    expect(() => parseDemoParams("?demo=rest&t=soon")).toThrow(/t=/);
    expect(() => parseDemoParams("?demo=rest&speed=0")).toThrow(/speed=/);
    expect(() => parseDemoParams("?demo=../secret")).toThrow(/fixture name/);
    expect(() => parseDemoParams("?demo=orb&stream=../secret")).toThrow(/fixture name/);
    expect(() => parseDemoParams("?demo=orb&size=big")).toThrow(/size=/);
  });
});
