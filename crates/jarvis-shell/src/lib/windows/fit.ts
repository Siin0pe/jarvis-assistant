// The reduced window grows to hold what it shows by the orb: the
// approval card, the notices, the menu; then it shrinks back to
// the orb. Its bottom right corner stays where the shell placed it
// (`hud_windows.rs`), so the orb does not move. Through Tauri's window API,
// with exactly the permissions of `capabilities/orb.json` (`outer-position`,
// `outer-size`, `scale-factor`, `set-size`, `set-position`).
//
// Tauri sizes a window that is not resizable by the user too: Windows moves
// it with `SetWindowPos`, macOS with `setContentSize`, GTK with
// `gtk_window_resize` (tao 0.38). Wayland lets no application place its
// windows (ADR-0044): there the window grows from its top left corner.

import { LogicalSize, PhysicalPosition, getCurrentWindow } from "@tauri-apps/api/window";

/** The orb's window at rest, in logical pixels (`tauri.conf.json`). */
export const ORB_WINDOW_SIZE = 96;

/** Room left around the content, in logical pixels: the orb sits 8 px in. */
export const ORB_WINDOW_MARGIN = 8;

/** A point or a size, in physical pixels. */
export interface Point {
  x: number;
  y: number;
}

/** What the fit needs of the window: Tauri's in the app, a fake in tests. */
export interface FitWindow {
  /** Top left corner, physical pixels. */
  outerPosition(): Promise<Point>;
  /** Size, physical pixels (`x` wide, `y` high). */
  outerSize(): Promise<Point>;
  /** Physical pixels per logical pixel. */
  scaleFactor(): Promise<number>;
  /** Sets the size, in logical pixels. */
  setSize(width: number, height: number): Promise<void>;
  /** Moves the top left corner, in physical pixels. */
  setPosition(at: Point): Promise<void>;
}

/** The window size, in logical pixels, that holds content of this size. */
export function windowSizeFor(contentWidth: number, contentHeight: number): Point {
  const side = (length: number) => Math.max(ORB_WINDOW_SIZE, Math.ceil(length) + 2 * ORB_WINDOW_MARGIN);
  return { x: side(contentWidth), y: side(contentHeight) };
}

/** Where a window of `size` keeps the bottom right corner of one at `at` of `was`. */
export function anchoredAt(at: Point, was: Point, size: Point): Point {
  return { x: at.x + was.x - size.x, y: at.y + was.y - size.y };
}

/**
 * Sizes a window to its content, one change at a time: a size asked for
 * while one is applied waits, and only the last one asked is applied.
 */
export class WindowFit {
  #wanted: Point | null = null;
  /**
   * The window as the last change left it: read from Tauri once, then kept,
   * never read back. GTK resizes asynchronously, and a size read right after
   * a change can still be the old one (tao 0.38 caches it until GTK's
   * `configure` event). `null` until the first read and after a failure.
   */
  #known: { at: Point; size: Point; logical: Point } | null = null;
  #running: Promise<void> | null = null;
  /** Counts the calls to `forget`: a change under way then keeps nothing. */
  #moves = 0;

  constructor(private readonly window: FitWindow) {}

  /**
   * Asks for a window of `size`, in logical pixels. Resolves once the
   * window has the last size asked for.
   *
   * @throws When Tauri refused a change; a size asked meanwhile is still
   * applied, and the window is read again before the next change.
   */
  fit(size: Point): Promise<void> {
    this.#wanted = size;
    this.#running ??= this.#apply().finally(() => {
      this.#running = null;
    });
    return this.#running;
  }

  /**
   * The shell moves this window to another screen: where it was is no longer
   * known, and is read again before the next change.
   */
  forget(): void {
    this.#moves += 1;
    this.#known = null;
  }

  async #apply(): Promise<void> {
    let failure: unknown = null;
    for (let wanted = this.#wanted; wanted !== null; wanted = this.#wanted) {
      this.#wanted = null;
      try {
        await this.#change(wanted);
      } catch (e: unknown) {
        this.#known = null;
        failure ??= e;
      }
    }
    if (failure !== null) throw failure;
  }

  async #change(wanted: Point): Promise<void> {
    const known = this.#known;
    const moves = this.#moves;
    if (known !== null && known.logical.x === wanted.x && known.logical.y === wanted.y) return;
    const [scale, at, was] = await Promise.all([
      this.window.scaleFactor(),
      known?.at ?? this.window.outerPosition(),
      known?.size ?? this.window.outerSize(),
    ]);
    const size = { x: Math.round(wanted.x * scale), y: Math.round(wanted.y * scale) };
    if (size.x === was.x && size.y === was.y) {
      this.#keep({ at, size, logical: wanted }, moves);
      return;
    }
    const moved = anchoredAt(at, was, size);
    await Promise.all([this.window.setSize(wanted.x, wanted.y), this.window.setPosition(moved)]);
    this.#keep({ at: moved, size, logical: wanted }, moves);
  }

  /** Keeps `known`, read when `moves` was counted, unless the shell moved the window since. */
  #keep(known: { at: Point; size: Point; logical: Point }, moves: number): void {
    if (moves === this.#moves) this.#known = known;
  }
}

/** The fit of the window this page runs in, over Tauri's API. */
export function tauriWindowFit(): WindowFit {
  const window = getCurrentWindow();
  return new WindowFit({
    outerPosition: () => window.outerPosition(),
    outerSize: async () => {
      const size = await window.outerSize();
      return { x: size.width, y: size.height };
    },
    scaleFactor: () => window.scaleFactor(),
    setSize: (width, height) => window.setSize(new LogicalSize(width, height)),
    setPosition: (at) => window.setPosition(new PhysicalPosition(at.x, at.y)),
  });
}
