import { describe, expect, it } from "vitest";

import { demoSend } from "./outcomes";

describe("demoSend", () => {
  it("answers status and profile.list from the fixtures written by Rust", async () => {
    const status = await demoSend({ type: "status" });
    expect(status.status).toBe("status");
    const profiles = await demoSend({ type: "profile.list" });
    expect(profiles).toMatchObject({ status: "profiles", active: "standard" });
  });

  it("refuses a command with no scripted answer, as the core does", async () => {
    expect(await demoSend({ type: "update.check" })).toEqual({
      status: "rejected",
      error: { code: "unavailable", command: "update.check" },
    });
  });

  it("gives a list's answers in order, then the last one to every later call", async () => {
    const set = () => demoSend({ type: "shortcut.set", action: "pause", keys: "Control+Shift+KeyJ" });
    const codes = [];
    for (let i = 0; i < 4; i++) {
      const outcome = await set();
      codes.push(outcome.status === "rejected" ? outcome.error.code : outcome.status);
    }
    expect(codes).toEqual(["shortcut_invalid", "shortcut_in_use", "accepted", "accepted"]);
  });
});
