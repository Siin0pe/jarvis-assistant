// The answer follows its last word (JAR-237): as words arrive, its box
// scrolls so the last line sits at the bottom of what is visible. A scroll
// up by the user suspends that until they come back to the bottom. Only a
// move up counts: the box's own scrolling goes down, smooth and so seen in
// several steps, and the text may grow under it between two steps (a word,
// its font loading) with no scroll at all.

/** What `Follow` reads and moves of a scrolling box: an `HTMLElement` has it. */
export interface ScrollBox {
  scrollTop: number;
  readonly scrollHeight: number;
  readonly clientHeight: number;
  scrollTo(options: ScrollToOptions): void;
}

/** How far from the very bottom still counts as at the bottom, in px: rounding of a scaled page. */
const AT_BOTTOM_PX = 2;

/** Whether `box` shows its last line. */
export function atBottom(box: ScrollBox): boolean {
  return box.scrollTop + box.clientHeight >= box.scrollHeight - AT_BOTTOM_PX;
}

/** Keeps a box on its last line, until the user scrolls up. */
export class Follow {
  /** Whether the box follows its last line. */
  following = true;
  /** Where the box was at the last scroll seen, to tell a scroll up. */
  #lastTop = 0;

  /** Starts over for a new answer: following, from the top. */
  reset(): void {
    this.following = true;
    this.#lastTop = 0;
  }

  /** Brings the last line to the bottom, at once when `instant`; nothing while suspended. */
  pin(box: ScrollBox, instant: boolean): void {
    if (!this.following) return;
    const top = box.scrollHeight - box.clientHeight;
    // Already there, to the pixel: the last line whole.
    if (top - box.scrollTop < 1) return;
    box.scrollTo({ top, behavior: instant ? "instant" : "smooth" });
  }

  /** Reads a scroll of the box: at the bottom it follows again, a scroll up suspends it. */
  scrolled(box: ScrollBox): void {
    const top = box.scrollTop;
    if (atBottom(box)) this.following = true;
    else if (top < this.#lastTop) this.following = false;
    this.#lastTop = top;
  }
}
