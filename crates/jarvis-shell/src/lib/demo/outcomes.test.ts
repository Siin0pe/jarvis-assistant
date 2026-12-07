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
    expect(await demoSend({ type: "memory.list" })).toEqual({
      status: "rejected",
      error: { code: "unavailable", command: "memory.list" },
    });
  });
});
