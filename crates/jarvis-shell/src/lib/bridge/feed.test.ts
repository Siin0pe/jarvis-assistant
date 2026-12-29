import { describe, expect, it } from "vitest";

import type { Event } from "../protocol/Event";
import type { EventEnvelope } from "../protocol/EventEnvelope";
import type { Feed } from "../protocol/Feed";
import { HudStore } from "../stores/hud.svelte";
import type { Snapshot } from "../stores/source";
import { CoreClock, type FeedTransport, TauriSource } from "./feed";

/** Written by `cargo test` from `jarvis-protocol` (`mock::feed`). */
const fixtures = import.meta.glob<Feed>("../protocol/fixtures/feed/*.json", { import: "default", eager: true });

function fixture(name: string): Snapshot {
  const feed = fixtures[`../protocol/fixtures/feed/${name}.json`];
  if (feed?.kind !== "snapshot") throw new Error(`no snapshot fixture ${name}`);
  return feed;
}

/** The shell's end: sends what the test asks, counts the acknowledgments. */
class FakeShell implements FeedTransport {
  acks = 0;
  #onMessage: ((feed: Feed) => void) | null = null;

  async subscribe(onMessage: (feed: Feed) => void): Promise<void> {
    this.#onMessage = onMessage;
  }

  async ack(): Promise<void> {
    this.acks += 1;
  }

  send(feed: Feed): void {
    if (this.#onMessage === null) throw new Error("not subscribed");
    this.#onMessage(feed);
  }
}

function envelope(seq: number, event: Event, turnId: string | null = null): EventEnvelope {
  return { seq, tsMs: 90_000 + seq, turnId, event };
}

async function connected(): Promise<{ shell: FakeShell; store: HudStore; errors: string[]; stop: () => void }> {
  const shell = new FakeShell();
  const errors: string[] = [];
  const clock = new CoreClock(() => 0);
  const store = new HudStore(clock);
  const stop = store.connect(new TauriSource(clock, (m) => errors.push(m), shell));
  await Promise.resolve();
  return { shell, store, errors, stop };
}

describe("the core's feed", () => {
  it("rebuilds the state from the snapshot, then applies the events after it", async () => {
    const { shell, store } = await connected();
    const snapshot = { ...fixture("snapshot_mid_turn"), missed: 0 };
    shell.send(snapshot);
    const turnId = snapshot.status.activeTurn;
    expect(store.state.turn).toMatchObject({ id: turnId, text: "À Lyon, il fait 12 degrés", status: "running" });
    expect(store.state.turn?.activity).toBe("text");
    expect(store.state.listen?.value).toBe("active");
    expect(store.state.reloaded).toBeNull();
    expect(store.state.speaking.value).toBe(snapshot.status.speaking);

    shell.send({
      kind: "events",
      events: [
        // Already in the snapshot: skipped, not appended twice.
        envelope(snapshot.seq, { type: "turn.delta", text: " et" }, turnId),
        envelope(snapshot.seq + 1, { type: "turn.delta", text: " du soleil." }, turnId),
      ],
    });
    expect(store.state.turn?.text).toBe("À Lyon, il fait 12 degrés du soleil.");
    expect(store.state.lostEvents).toBe(0);
    expect(shell.acks).toBe(2);
  });

  it("after a lag, replaces what the HUD showed and says how much was lost", async () => {
    const { shell, store } = await connected();
    shell.send({ ...fixture("snapshot_mid_turn"), missed: 0, seq: 10, status: { ...fixture("snapshot_mid_turn").status, activeTurn: null }, session: null });
    shell.send({ kind: "events", events: [envelope(11, { type: "turn.started", lang: "fr", input: { source: "text", text: "Avant" } }, "old")] });
    expect(store.state.turn?.id).toBe("old");

    const lagged = fixture("snapshot_mid_turn");
    shell.send(lagged);
    expect(store.state.turn?.id).toBe(lagged.status.activeTurn);
    expect(store.state.turn?.text).toBe("À Lyon, il fait 12 degrés");
    expect(store.state.seq).toBe(lagged.seq);
    expect(store.state.lostEvents).toBe(lagged.missed);
    expect(store.state.reloaded).toEqual({ missed: lagged.missed, atMs: lagged.tsMs });
    expect(shell.acks).toBe(3);
  });

  it("shows the first word of a turn the snapshot reads, from its latency", async () => {
    const { shell, store } = await connected();
    const snapshot = fixture("snapshot_mid_turn");
    const ended = snapshot.session?.turns[0];
    if (ended === undefined || snapshot.session === null) throw new Error("no ended turn in the fixture");
    shell.send({
      ...snapshot,
      missed: 0,
      status: { ...snapshot.status, activeTurn: null },
      session: { ...snapshot.session, turns: [ended] },
    });
    expect(store.state.turn?.id).toBe(ended.id);
    expect(store.state.turn?.firstWordMs).toBe(ended.latency?.firstWordMs);
    expect(store.state.turn?.firstWordMs).not.toBeNull();
  });

  it("applies and acknowledges nothing once stopped", async () => {
    const { shell, store, stop } = await connected();
    stop();
    shell.send(fixture("snapshot_mid_turn"));
    expect(store.state.seq).toBeNull();
    expect(shell.acks).toBe(0);
  });

  it("reports a message it could not apply, and still acknowledges it", async () => {
    const shell = new FakeShell();
    const errors: string[] = [];
    const source = new TauriSource(new CoreClock(() => 0), (m) => errors.push(m), shell);
    source.start(
      () => {},
      () => {
        throw new Error("bad snapshot");
      },
    );
    await Promise.resolve();
    shell.send(fixture("snapshot_mid_turn"));
    expect(errors).toEqual(["bad snapshot"]);
    expect(shell.acks).toBe(1);
  });

  it("applies the rest of a batch when one event fails, and reports it once", async () => {
    const shell = new FakeShell();
    const errors: string[] = [];
    const applied: string[] = [];
    const source = new TauriSource(new CoreClock(() => 0), (m) => errors.push(m), shell);
    source.start(
      (e) => {
        if (e.event.type !== "turn.delta") throw new Error("not a delta");
        if (e.event.text === "a") throw new Error("bad event");
        applied.push(e.event.text);
      },
      () => {},
    );
    await Promise.resolve();
    shell.send({
      kind: "events",
      events: [envelope(1, { type: "turn.delta", text: "a" }), envelope(2, { type: "turn.delta", text: "b" })],
    });
    expect(applied).toEqual(["b"]);
    expect(errors).toEqual(["bad event"]);
    expect(shell.acks).toBe(1);
  });

  it("reports a feed that cannot open", async () => {
    const errors: string[] = [];
    const clock = new CoreClock(() => 0);
    const failing: FeedTransport = {
      subscribe: () => Promise.reject(new Error("not in Tauri")),
      ack: () => Promise.resolve(),
    };
    new HudStore(clock).connect(new TauriSource(clock, (m) => errors.push(m), failing));
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(errors).toEqual(["not in Tauri"]);
  });
});

describe("CoreClock", () => {
  it("follows the core's time between messages, never backwards", () => {
    let machine = 1_000;
    const clock = new CoreClock(() => machine);
    clock.align(5_000);
    machine += 250;
    expect(clock.now()).toBe(5_250);
    clock.align(4_000);
    expect(clock.now()).toBe(5_250);
    clock.align(6_000);
    expect(clock.now()).toBe(6_000);
  });
});
