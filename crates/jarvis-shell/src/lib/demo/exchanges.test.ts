// The demo's recorded history answers the commands the history screen
// really sends: same page size, any key order.
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import { HISTORY_PAGE_SIZE } from "../history/list.svelte";
import { canonical, exchangeSend, loadExchanges } from "./exchanges";

describe("canonical", () => {
  it("gives one text to objects equal but for their key order", () => {
    expect(canonical({ b: 1, a: { d: null, c: [2, 1] } })).toBe(canonical({ a: { c: [2, 1], d: null }, b: 1 }));
  });
});

describe("the recorded history", () => {
  it("pages by the history screen's page size", async () => {
    const set = await loadExchanges("history");
    const limits = new Set(set?.exchanges.flatMap((e) => (e.command.type === "history.list" ? [e.command.limit] : [])));
    expect([...limits]).toEqual([HISTORY_PAGE_SIZE]);
  });

  it("answers the screen's first page, written in another key order, and passes the rest on", async () => {
    const set = await loadExchanges("history");
    if (set === null) throw new Error("no history fixture");
    const otherwise = vi.fn<Send>(async (command) => ({
      status: "rejected",
      error: { code: "unavailable", command: command.type },
    }));
    const send = exchangeSend(set, otherwise);
    const outcome = await send({ limit: HISTORY_PAGE_SIZE, after: null, query: null, type: "history.list" });
    expect(outcome.status === "sessions" && outcome.sessions.length).toBe(HISTORY_PAGE_SIZE);
    await send({ type: "status" });
    expect(otherwise).toHaveBeenCalledWith({ type: "status" });
  });
});
