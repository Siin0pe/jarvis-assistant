// The answer follows its last word, until the user scrolls up (JAR-237).
import { describe, expect, it } from "vitest";
import { Follow, type ScrollBox } from "./follow";

/** A box 100 px high over `height` px of text; a smooth scroll moves in steps the test plays. */
class FakeBox implements ScrollBox {
  scrollTop = 0;
  readonly clientHeight = 100;
  /** Where a smooth scroll heads, until the test plays it. */
  heading: number | null = null;
  readonly asked: ScrollToOptions[] = [];

  constructor(public scrollHeight: number) {}

  scrollTo(options: ScrollToOptions): void {
    this.asked.push(options);
    const top = Math.min(options.top ?? 0, this.scrollHeight - this.clientHeight);
    if (options.behavior === "smooth") this.heading = top;
    else this.scrollTop = top;
  }

  /** Moves to `top` and reports it, as the browser's scroll event. */
  scroll(follow: Follow, top: number): void {
    this.scrollTop = top;
    follow.scrolled(this);
  }
}

describe("Follow", () => {
  it("shows the first lines, then brings the last line to the bottom as text arrives", () => {
    const follow = new Follow();
    const box = new FakeBox(80);
    // The text fits: nothing to scroll.
    follow.pin(box, true);
    expect(box.asked).toEqual([]);
    box.scrollHeight = 260;
    follow.pin(box, true);
    expect(box.asked).toEqual([{ top: 160, behavior: "instant" }]);
    expect(box.scrollTop).toBe(160);
  });

  it("scrolls smoothly, and its own steps toward the bottom do not suspend it", () => {
    const follow = new Follow();
    const box = new FakeBox(400);
    follow.pin(box, false);
    expect(box.asked).toEqual([{ top: 300, behavior: "smooth" }]);
    for (const top of [40, 120, 230]) {
      box.scroll(follow, top);
      expect(follow.following).toBe(true);
    }
    box.scroll(follow, 300);
    expect(follow.following).toBe(true);
  });

  it("suspends on a scroll up by the user, and follows again back at the bottom", () => {
    const follow = new Follow();
    const box = new FakeBox(400);
    follow.pin(box, true);
    box.scroll(follow, 300);
    // The user reads back.
    box.scroll(follow, 180);
    expect(follow.following).toBe(false);
    // Words keep arriving: the box stays where the user put it.
    box.scrollHeight = 500;
    follow.pin(box, true);
    expect(box.scrollTop).toBe(180);
    expect(box.asked).toHaveLength(1);
    // Down, but not to the bottom: still suspended.
    box.scroll(follow, 300);
    expect(follow.following).toBe(false);
    // Back at the bottom: it follows again.
    box.scroll(follow, 400);
    expect(follow.following).toBe(true);
    box.scrollHeight = 600;
    follow.pin(box, true);
    expect(box.scrollTop).toBe(500);
  });

  it("suspends on a scroll up during its own smooth scroll", () => {
    const follow = new Follow();
    const box = new FakeBox(400);
    follow.pin(box, false);
    box.scroll(follow, 150);
    box.scroll(follow, 90);
    expect(follow.following).toBe(false);
  });

  it("keeps following when the text shrinks under it, the browser pulling the box up to its end", () => {
    const follow = new Follow();
    const box = new FakeBox(400);
    follow.pin(box, true);
    box.scroll(follow, 300);
    // Written smaller: 300 px of text, the browser clamps the box to 200.
    box.scrollHeight = 300;
    box.scroll(follow, 200);
    expect(follow.following).toBe(true);
  });

  it("keeps following when the text grew between its own scroll and the scroll event", () => {
    const follow = new Follow();
    const box = new FakeBox(400);
    follow.pin(box, true);
    // The font loads before the browser reports the scroll: 100 px more.
    box.scrollHeight = 500;
    box.scroll(follow, 300);
    expect(follow.following).toBe(true);
    follow.pin(box, true);
    expect(box.scrollTop).toBe(400);
  });

  it("follows again from the top for a new answer", () => {
    const follow = new Follow();
    const box = new FakeBox(400);
    box.scroll(follow, 300);
    box.scroll(follow, 100);
    expect(follow.following).toBe(false);
    follow.reset();
    expect(follow.following).toBe(true);
  });
});
