// Whether this window is seen (JAR-136): it freezes the animations of a
// hidden window (§ 6.5) and tells the core, which sends telemetry and sound
// levels only while the HUD is visible (§ 6.7). Each window reports itself:
// the shell counts the HUD visible while one of its windows is.

import type { Send } from "../bridge/send";

/** The page this window shows, as `document` gives it. */
export interface Page {
  readonly visibilityState: DocumentVisibilityState;
  readonly documentElement: HTMLElement;
  addEventListener(type: "visibilitychange", listener: () => void): void;
  removeEventListener(type: "visibilitychange", listener: () => void): void;
}

/** This window's visibility, kept from the page's `visibilitychange`. */
export class Visibility {
  /** `true` while the window is seen. */
  visible: boolean = $state(true);

  /**
   * @param page The page: `document` in the app, a fake in tests.
   * @param send Sends `hud.visibility` to the core; `null` in a demo,
   * which has no core.
   */
  constructor(
    private readonly page: Page,
    private readonly send: Send | null,
  ) {}

  /**
   * Reads the page's visibility now and at each change, until the returned
   * function is called. Each change is sent to the core, the first reading
   * too; `data-hidden` on the root element pauses the CSS animations.
   */
  start(): () => void {
    const read = () => this.report();
    read();
    this.page.addEventListener("visibilitychange", read);
    return () => this.page.removeEventListener("visibilitychange", read);
  }

  /** Reads the page's visibility and says it to the core, changed or not. */
  report(): void {
    this.#set(this.page.visibilityState === "visible");
  }

  #set(visible: boolean): void {
    this.visible = visible;
    this.page.documentElement.toggleAttribute("data-hidden", !visible);
    this.send?.({ type: "hud.visibility", visible }).then(
      (outcome) => {
        if (outcome.status === "rejected") console.warn("hud.visibility refused", outcome.error);
      },
      (e: unknown) => console.error("hud.visibility not sent", e),
    );
  }
}
