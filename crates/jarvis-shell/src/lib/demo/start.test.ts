import { afterEach, describe, expect, it } from "vitest";
import type { Component } from "svelte";
import { loadFixture } from "./fixtures";
import { demoPages } from "./pages";
import { startDemo } from "./start";

describe("startDemo", () => {
  afterEach(() => {
    delete demoPages.test_page;
  });

  it("opens a registered page before any fixture", async () => {
    const page = (() => {}) as unknown as Component;
    demoPages.test_page = page;
    expect(await startDemo({ name: "test_page", atMs: null, speed: 1 })).toEqual({ kind: "page", page });
  });

  it("names the demos it knows when asked for another", async () => {
    await expect(startDemo({ name: "nothing_like_this", atMs: null, speed: 1 })).rejects.toThrow(
      /no demo named nothing_like_this; known: .*tool_turn/,
    );
  });

  it("replays a fixture stopped at t into a store on the replay clock", async () => {
    const events = await loadFixture("permission_ask");
    if (events === null) throw new Error("no permission_ask fixture");
    const demo = await startDemo({ name: "permission_ask", atMs: 1_000, speed: 3 });
    if (demo.kind !== "replay") throw new Error("not a replay");
    expect(demo.store.clock.now()).toBe(events[0].tsMs + 1_000);
    // The full screen's entry starts with the replay; no pages without `&sources`.
    expect(demo.props).toEqual({ openedAtMs: events[0].tsMs, sources: [] });
    expect(demo.store.state.turn?.status).toBe("waiting_permission");
    demo.stop();
  });

  it("starts a new count when a store connects a new stream", async () => {
    const first = await startDemo({ name: "rest", atMs: null, speed: 1 });
    if (first.kind !== "replay") throw new Error("not a replay");
    first.stop();
    const events = await loadFixture("paused");
    if (events === null) throw new Error("no paused fixture");
    const { ReplayClock, ReplaySource } = await import("./replay");
    const clock = new ReplayClock(events[0].tsMs, 1_000, 1);
    first.store.connect(new ReplaySource(events, clock));
    expect(first.store.state.listen?.value).toBe("paused");
  });
});
