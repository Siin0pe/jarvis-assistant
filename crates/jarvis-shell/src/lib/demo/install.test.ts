// The first launch's demo stream (JAR-158): the mockup's instant, the
// failure, the resumed download and the end.
import { describe, expect, it } from "vitest";
import { installAt, ONBOARDING_END_MS, ONBOARDING_STILL_MS } from "./install";

describe("the first launch's demo stream", () => {
  it("draws the mockup's instant: 8,1 Go of 13,4 Go, about 3 minutes left", () => {
    const install = installAt(ONBOARDING_STILL_MS);
    expect(install.phase).toBe("running");
    expect(install.doneBytes).toBe(8_102_123_189);
    expect(install.totalBytes).toBe(13_402_123_189);
    expect(install.remainingMs).toBe(180_000);
    expect(install.items.map((item) => [item.part, item.status.state])).toEqual([
      ["language", "downloading"],
      ["vision", "waiting"],
      ["listening", "ready"],
      ["voice", "ready"],
    ]);
  });

  it("fails the language model, then resumes it from the bytes kept", () => {
    const failed = installAt(3_000);
    expect(failed.phase).toBe("failed");
    expect(failed.items[0].status.state).toBe("failed");
    expect(failed.items[0].doneBytes).toBe(7_400_000_000);

    const resumed = installAt(3_400);
    expect(resumed.phase).toBe("running");
    expect(resumed.items[0].status.state).toBe("downloading");
    expect(resumed.items[0].doneBytes).toBe(7_400_000_000);
  });

  it("ends with every model ready after five seconds", () => {
    expect(installAt(4_999).phase).toBe("running");
    const end = installAt(ONBOARDING_END_MS);
    expect(end.phase).toBe("ready");
    expect(end.doneBytes).toBe(end.totalBytes);
    expect(end.items.every((item) => item.status.state === "ready")).toBe(true);
  });
});
