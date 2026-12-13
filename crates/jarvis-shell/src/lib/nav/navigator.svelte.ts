// The main window's navigation: the screen shown, moved by the
// user (buttons, Escape) and by the core (`ui.show`). A plain state: the
// four screens need no routing library.

import type { HudView } from "../protocol/HudView";
import type { Since } from "../stores/hud";
import type { WindowSwitch } from "../windows/switch";
import { FULLSCREEN, closes, fromKey, fromView, type Move, type Screen } from "./screen";

/** Where the settings or the history were opened from, and go back to. */
type Origin = "fullscreen" | "orb";

/** The screen shown and the way to the other window. */
export class Navigator {
  /** The screen of the main window. */
  screen: Screen;
  /** Why the last window switch failed, `null` when it did not. */
  failure: string | null = $state(null);
  /**
   * The last `ui.show` followed, so each is followed once. Compared by
   * identity: the store keeps a new object per event, and two events can
   * share a millisecond.
   */
  #followed: Since<HudView> | null = null;
  /** Where the settings or the history shown were opened from. */
  #origin: Origin = "fullscreen";

  /**
   * @param windows Carries the moves between the two windows.
   * @param screen The screen shown first.
   */
  constructor(
    private readonly windows: WindowSwitch,
    screen: Screen = FULLSCREEN,
  ) {
    this.screen = $state(screen);
  }

  /**
   * Shows `screen` in the main window, from the main window itself: the
   * settings or the history opened from the full screen go back to it.
   */
  open(screen: Screen): void {
    if (closes(screen) && !closes(this.screen)) this.#origin = "fullscreen";
    this.screen = screen;
  }

  /**
   * Closes the settings or the history (Escape, « Revenir à Jarvis », a
   * `ui.show` back): the full screen when they were opened from it, the orb
   * when they were opened from the orb, the main window hidden again.
   */
  async back(): Promise<void> {
    const origin = this.#origin;
    this.#origin = "fullscreen";
    // Hidden first, so the full screen does not show on the way to the orb.
    if (origin === "orb") await this.reduce();
    this.screen = FULLSCREEN;
  }

  /** Hides the main window for the orb (Escape, the tray's « Passer en mode orbe » through `ui.show`). */
  reduce(): Promise<void> {
    return this.#switch(() => this.windows.reduce());
  }

  /** Applies a key pressed in the main window. */
  key(key: string): Promise<void> {
    return this.#local(fromKey(this.screen, key));
  }

  /**
   * Follows the core's last `ui.show` once: its screen, with the main
   * window brought back if it was reduced, or the orb. A view already
   * followed is not applied again, so the user can move away from it. The
   * settings or the history opened while the orb is shown go back to it.
   */
  async follow(view: Since<HudView> | null): Promise<void> {
    if (view === null || view === this.#followed) return;
    this.#followed = view;
    const move = fromView(this.screen, view.value);
    if (move.kind !== "show") return this.#local(move);
    if (closes(move.screen)) {
      if (await this.#reduced()) this.#origin = "orb";
      else if (!closes(this.screen)) this.#origin = "fullscreen";
    }
    this.screen = move.screen;
    return this.#switch(() => this.windows.restore());
  }

  /** Whether the orb is shown; the full screen when that cannot be read. */
  async #reduced(): Promise<boolean> {
    try {
      return await this.windows.reduced();
    } catch (e) {
      console.warn("the main window's state could not be read", e);
      return false;
    }
  }

  #local(move: Move): Promise<void> {
    switch (move.kind) {
      case "show":
        this.open(move.screen);
        return Promise.resolve();
      case "reduce":
        return this.reduce();
      case "back":
        return this.back();
      case "stay":
        return Promise.resolve();
    }
  }

  async #switch(run: () => Promise<void>): Promise<void> {
    try {
      await run();
      this.failure = null;
    } catch (e) {
      console.error("the window could not be switched", e);
      this.failure = e instanceof Error ? e.message : String(e);
    }
  }
}
