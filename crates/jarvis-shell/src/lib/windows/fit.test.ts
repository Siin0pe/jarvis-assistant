import { describe, expect, it } from "vitest";
import { WindowFit, anchoredAt, windowSizeFor, type FitWindow, type Point } from "./fit";

/** A window at `at`, of `size` physical pixels, at `scale`; logs its changes. */
function fakeWindow(at: Point, size: Point, scale = 1) {
  const log: string[] = [];
  let release: (() => void) | null = null;
  const state = { at, size, hold: false };
  const window: FitWindow = {
    outerPosition: async () => state.at,
    outerSize: async () => state.size,
    scaleFactor: async () => scale,
    setSize: async (w, h) => {
      if (state.hold) await new Promise<void>((r) => (release = r));
      log.push(`size ${w}x${h}`);
      state.size = { x: Math.round(w * scale), y: Math.round(h * scale) };
    },
    setPosition: async (p) => {
      log.push(`at ${p.x},${p.y}`);
      state.at = p;
    },
  };
  return { window, log, state, release: () => release?.() };
}

describe("the reduced window's size", () => {
  it("holds the content and its margin, never under the orb's 96 px", () => {
    expect(windowSizeFor(80, 80)).toEqual({ x: 96, y: 96 });
    expect(windowSizeFor(300.2, 80)).toEqual({ x: 317, y: 96 });
  });

  it("keeps the bottom right corner", () => {
    expect(anchoredAt({ x: 1792, y: 952 }, { x: 96, y: 96 }, { x: 400, y: 300 })).toEqual({ x: 1488, y: 748 });
  });
});

describe("fitting the window", () => {
  it("grows up and left, in physical pixels on a scaled screen", async () => {
    const fake = fakeWindow({ x: 3584, y: 1904 }, { x: 192, y: 192 }, 2);
    await new WindowFit(fake.window).fit({ x: 300, y: 96 });
    expect(fake.log).toEqual(["size 300x96", "at 3176,1904"]);
    expect(fake.state.size).toEqual({ x: 600, y: 192 });
  });

  it("does nothing when the size is already right", async () => {
    const fake = fakeWindow({ x: 10, y: 10 }, { x: 96, y: 96 });
    await new WindowFit(fake.window).fit({ x: 96, y: 96 });
    expect(fake.log).toEqual([]);
  });

  it("applies only the last size asked while one is applied", async () => {
    const fake = fakeWindow({ x: 1000, y: 1000 }, { x: 96, y: 96 });
    const fit = new WindowFit(fake.window);
    fake.state.hold = true;
    const first = fit.fit({ x: 200, y: 96 });
    await Promise.resolve();
    await Promise.resolve();
    fake.state.hold = false;
    void fit.fit({ x: 300, y: 96 });
    const second = fit.fit({ x: 96, y: 96 });
    fake.release();
    await Promise.all([first, second]);
    // The first size, then straight back to the last one asked (the size
    // and the move of one change are sent together).
    expect(fake.log).toEqual(["at 896,1000", "size 200x96", "size 96x96", "at 1000,1000"]);
  });

  it("asks Tauri nothing for the size it applied last", async () => {
    const fake = fakeWindow({ x: 1000, y: 1000 }, { x: 96, y: 96 });
    let reads = 0;
    const counted = { ...fake.window, outerSize: async () => (reads++, fake.state.size) };
    const fit = new WindowFit(counted);
    await fit.fit({ x: 200, y: 96 });
    await fit.fit({ x: 200, y: 96 });
    expect(reads).toBe(1);
  });

  it("never reads back a size it set: GTK may not have applied it yet", async () => {
    const fake = fakeWindow({ x: 1000, y: 1000 }, { x: 96, y: 96 });
    let reads = 0;
    const stale = { ...fake.window, outerSize: async () => (reads++, { x: 96, y: 96 }) };
    const fit = new WindowFit(stale);
    await fit.fit({ x: 200, y: 96 });
    await fit.fit({ x: 96, y: 96 });
    expect(reads).toBe(1);
    expect(fake.log).toEqual(["size 200x96", "at 896,1000", "size 96x96", "at 1000,1000"]);
  });

  it("reads its place again once the shell moved it to another screen", async () => {
    const fake = fakeWindow({ x: 1000, y: 1000 }, { x: 96, y: 96 });
    const fit = new WindowFit(fake.window);
    await fit.fit({ x: 200, y: 96 });
    await fit.fit({ x: 96, y: 96 });
    fake.state.at = { x: 3000, y: 500 };
    fit.forget();
    await fit.fit({ x: 200, y: 96 });
    expect(fake.log.at(-1)).toBe("at 2896,500");
  });

  it("keeps nothing of a change under way when the shell moves it", async () => {
    const fake = fakeWindow({ x: 1000, y: 1000 }, { x: 96, y: 96 });
    const fit = new WindowFit(fake.window);
    fake.state.hold = true;
    const first = fit.fit({ x: 200, y: 96 });
    await new Promise((resolve) => setTimeout(resolve, 0));
    fit.forget();
    fake.state.hold = false;
    fake.release();
    await first;
    fake.state.at = { x: 3000, y: 500 };
    await fit.fit({ x: 96, y: 96 });
    expect(fake.log.at(-1)).toBe("at 3104,500");
  });

  it("still applies a size asked while a change failed, then reports the failure", async () => {
    const fake = fakeWindow({ x: 1000, y: 1000 }, { x: 96, y: 96 });
    let fail = true;
    const flaky = {
      ...fake.window,
      setPosition: async (p: Point) => {
        await Promise.resolve();
        if (fail) {
          fail = false;
          throw new Error("ipc");
        }
        return fake.window.setPosition(p);
      },
    };
    const fit = new WindowFit(flaky);
    const first = fit.fit({ x: 300, y: 200 });
    void fit.fit({ x: 96, y: 96 }).catch(() => {});
    await expect(first).rejects.toThrow("ipc");
    // The failed move left the window 300 × 200 at its old corner: it is
    // read again, and the next change keeps that window's bottom right.
    expect(fake.log.at(-1)).toBe("at 1204,1104");
    expect(fake.state.size).toEqual({ x: 96, y: 96 });
  });
});
