// The main window's navigation (JAR-136): the screen shown, moved by the
// user (buttons, Escape) and by the core (`ui.show`). A plain state: the
// four screens need no routing library.

import type { HudView } from "../protocol/HudView";
import type { Since } from "../stores/hud";
import type { WindowSwitch } from "../windows/switch";
import { FULLSCREEN, fromKey, fromView, type Move, type Screen } from "./screen";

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

  /** Shows `screen` in the main window, from the main window itself. */
  open(screen: Screen): void {
    this.screen = screen;
  }

  /** Hides the main window for the orb (Escape, the tray's « Mode orbe » through `ui.show`). */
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
   * followed is not applied again, so the user can move away from it.
   */
  follow(view: Since<HudView> | null): Promise<void> {
    if (view === null || view === this.#followed) return Promise.resolve();
    this.#followed = view;
    const move = fromView(this.screen, view.value);
    if (move.kind !== "show") return this.#local(move);
    this.screen = move.screen;
    return this.#switch(() => this.windows.restore());
  }

  #local(move: Move): Promise<void> {
    switch (move.kind) {
      case "show":
        this.open(move.screen);
        return Promise.resolve();
      case "reduce":
        return this.reduce();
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
