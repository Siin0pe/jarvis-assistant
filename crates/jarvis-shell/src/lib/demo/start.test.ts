import { afterEach, describe, expect, it } from "vitest";
import type { Component } from "svelte";
import { Reveal } from "../fullscreen/answer/reveal";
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
    // The full screen's entry starts with the replay.
    expect(demo.props).toEqual({ openedAtMs: events[0].tsMs });
    expect(demo.store.state.turn?.status).toBe("waiting_permission");
    demo.stop();
  });

  it.each(["long_answer", "answer_stream", "web_search"])(
    "shows every word of %s, which has no voice event",
    async (name) => {
      const demo = await startDemo({ name, atMs: 100_000, speed: 1 });
      if (demo.kind !== "replay") throw new Error("not a replay");
      const answer = demo.store.state.turn?.answer;
      if (answer === undefined) throw new Error("no turn");
      expect(answer.words.length).toBeGreaterThan(0);
      expect(new Reveal().times(answer)).toHaveLength(answer.words.length);
      demo.stop();
    },
  );

  it("keeps the answer of a spoken stream tied to the voice, after a silent one", async () => {
    const silent = await startDemo({ name: "web_search", atMs: 0, speed: 1 });
    if (silent.kind !== "replay") throw new Error("not a replay");
    silent.stop();
    const spoken = await startDemo({ name: "full_turn", atMs: 100_000, speed: 1 });
    if (spoken.kind !== "replay") throw new Error("not a replay");
    expect(spoken.store.state.voiceOutput).toBe(true);
    expect(spoken.store.state.turn?.answer.voiced).not.toBeNull();
    spoken.stop();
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
