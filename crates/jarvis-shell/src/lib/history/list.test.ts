// The history's list: the first page of a search, the next pages, and the
// failures, against a fake core.
import { describe, expect, it, vi } from "vitest";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { SessionSummary } from "../protocol/SessionSummary";
import type { Send } from "../bridge/send";
import { HISTORY_PAGE_SIZE, HistoryList as List, queryOf } from "./list.svelte";

/** A list on a fixed clock. */
const listOn = (send: Send, now = () => 1_000) => new List(send, { now });

/** A fake core answering each call with the next of `outcomes`. */
const answers = (...outcomes: (CommandOutcome | Error)[]) => {
  const send = vi.fn<(c: Command) => Promise<CommandOutcome>>();
  for (const o of outcomes) {
    if (o instanceof Error) send.mockRejectedValueOnce(o);
    else send.mockResolvedValueOnce(o);
  }
  return send;
};

const summary = (id: string, updatedAtMs: number): SessionSummary => ({
  id,
  preview: `demande ${id}`,
  turnCount: 1,
  createdAtMs: updatedAtMs,
  updatedAtMs,
});

const page = (ids: string[], next: string | null): CommandOutcome => ({
  status: "sessions",
  sessions: ids.map((id, n) => summary(id, 1_000 - n)),
  next: next === null ? null : { updatedAtMs: 500, sessionId: next },
});

/** A fake core whose answers the test releases one by one. */
function heldCore() {
  const calls: { command: Command; answer: (o: CommandOutcome) => void }[] = [];
  const send = vi.fn(
    (command: Command) => new Promise<CommandOutcome>((answer) => calls.push({ command, answer })),
  );
  return { send, calls };
}

describe("nowMs", () => {
  it("is read again with each page, so the days are named after midnight too", async () => {
    let now = 1_000;
    const list = listOn(async () => page(["a"], "a"), () => now);
    await list.search("");
    expect(list.nowMs).toBe(1_000);
    now = 2_000;
    await list.search("x");
    expect(list.nowMs).toBe(2_000);
  });
});

describe("queryOf", () => {
  it("sends no search for an empty or blank text, and the trimmed text otherwise", () => {
    expect(queryOf("")).toBeNull();
    expect(queryOf("   ")).toBeNull();
    expect(queryOf("  build ")).toBe("build");
  });
});

describe("HistoryList", () => {
  it("asks for the first page of a search and shows it", async () => {
    const send = vi.fn(async (_: Command) => page(["a", "b"], null));
    const list = listOn(send);
    await list.search(" build ");
    expect(send).toHaveBeenCalledWith({ type: "history.list", query: "build", after: null, limit: HISTORY_PAGE_SIZE });
    expect(list.sessions.map((s) => s.id)).toEqual(["a", "b"]);
    expect([list.query, list.loading, list.failure, list.next]).toEqual(["build", false, null, null]);
  });

  it("adds the next page after the cursor of the previous one, then stops at the last", async () => {
    const send = answers(page(["a", "b"], "b"), page(["c"], null));
    const list = listOn(send);
    await list.search("");
    await list.more();
    expect(send).toHaveBeenLastCalledWith({
      type: "history.list",
      query: null,
      after: { updatedAtMs: 500, sessionId: "b" },
      limit: HISTORY_PAGE_SIZE,
    });
    expect(list.sessions.map((s) => s.id)).toEqual(["a", "b", "c"]);
    await list.more();
    expect(send).toHaveBeenCalledTimes(2);
  });

  it("keeps the search when it asks for the next page", async () => {
    const send = answers(page(["a"], "a"), page(["b"], null));
    const list = listOn(send);
    await list.search("build");
    await list.more();
    expect(send.mock.calls[1][0]).toMatchObject({ query: "build" });
  });

  it("asks for one next page at a time", async () => {
    const core = heldCore();
    const list = listOn(core.send);
    const first = list.search("");
    core.calls[0].answer(page(["a"], "a"));
    await first;
    const more = list.more();
    void list.more();
    expect(core.calls).toHaveLength(2);
    core.calls[1].answer(page(["b"], null));
    await more;
    expect(list.sessions.map((s) => s.id)).toEqual(["a", "b"]);
  });

  it("drops the late answer of a search replaced by another", async () => {
    const core = heldCore();
    const list = listOn(core.send);
    const older = list.search("b");
    const newer = list.search("bu");
    core.calls[1].answer(page(["bu"], null));
    await newer;
    core.calls[0].answer(page(["b1", "b2"], null));
    await older;
    expect(list.sessions.map((s) => s.id)).toEqual(["bu"]);
    expect(list.query).toBe("bu");
  });

  it("drops a next page that comes after a new search", async () => {
    const core = heldCore();
    const list = listOn(core.send);
    const first = list.search("");
    core.calls[0].answer(page(["a"], "a"));
    await first;
    const more = list.more();
    const search = list.search("x");
    core.calls[2].answer(page(["x"], null));
    await search;
    core.calls[1].answer(page(["old"], null));
    await more;
    expect(list.sessions.map((s) => s.id)).toEqual(["x"]);
  });

  it("says the history is unavailable when the core cannot read it", async () => {
    const list = listOn(async () => ({ status: "rejected", error: { code: "history_unavailable" } }));
    await list.search("");
    expect([list.failure, list.sessions]).toEqual(["unavailable", []]);
  });

  it("says it failed when no core answers, and recovers on the next search", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    const send = answers(new Error("not in Tauri"), page(["a"], null));
    const list = listOn(send);
    await list.search("");
    expect(list.failure).toBe("failed");
    await list.search("");
    expect([list.failure, list.sessions.length]).toEqual([null, 1]);
    error.mockRestore();
  });

  it("keeps the pages loaded when a next one fails, and tries again", async () => {
    const send = answers(page(["a"], "a"), { status: "rejected", error: { code: "history_unavailable" } }, page(["b"], null));
    const list = listOn(send);
    await list.search("");
    await list.more();
    expect([list.moreFailure, list.sessions.length, list.next]).toEqual(["unavailable", 1, { updatedAtMs: 500, sessionId: "a" }]);
    await list.more();
    expect([list.moreFailure, list.sessions.map((s) => s.id)]).toEqual([null, ["a", "b"]]);
  });

  it("is blank when the whole history has nothing to show, never for a search", async () => {
    const list = listOn(answers(page([], null), page([], null)));
    await list.search("");
    expect(list.blank).toBe("empty");
    await list.search("build");
    expect(list.blank).toBeNull();
  });

  it("stays blank while the history that could not be read is asked again", async () => {
    const list = listOn(async () => ({ status: "rejected", error: { code: "history_unavailable" } }));
    await list.search("");
    const again = list.search("");
    expect(list.blank).toBe("unavailable");
    await again;
  });
});
