// The theme in use, as the core last said it: `status` when the
// window opens, then each `theme.select` it accepted and each
// `theme.changed`, the latest winning. The core records the theme and
// publishes `theme.changed` at once; this only remembers what it
// said, so the window keeps its colours until the events reach the HUD.
// It decides nothing: a refused choice changes nothing.

import type { Send } from "../bridge/send";
import type { Appearance } from "../protocol/Appearance";
import type { Theme } from "../protocol/Theme";
import { type Sentence, texts } from "../texts";

/** The appearance `theme` asks for: dark until the core said one. */
function appearanceOf(theme: Theme | null): Appearance {
  return theme?.appearance ?? "dark";
}

/**
 * Draws the theme `said` returns on the whole document, through the tokens'
 * `[data-theme]` sets. Each window calls it while it is created.
 */
export function drawTheme(said: () => Theme | null): void {
  $effect(() => {
    document.documentElement.dataset.theme = appearanceOf(said());
  });
}

export class ThemeChoice {
  /** The theme in use; `null` until the core said it. */
  current: Theme | null = $state(null);
  #problem: Sentence | null = $state(null);
  /** A `theme.select` waits for the core's answer. */
  busy = $state(false);

  readonly #send: Send;

  constructor(send: Send) {
    this.#send = send;
  }

  /** Why the last read or choice failed, for the user; `null` otherwise. */
  get problem(): string | null {
    return this.#problem?.() ?? null;
  }

  /** The appearance in use: the core's, dark until it is known. */
  get appearance(): Appearance {
    return appearanceOf(this.current);
  }

  /** Reads the theme in use from `status`. */
  async load(): Promise<void> {
    try {
      const outcome = await this.#send({ type: "status" });
      if (outcome.status !== "status") throw new Error(outcome.status);
      // A `theme.changed` or an accepted choice is newer than this answer.
      this.current ??= outcome.core.theme;
    } catch {
      this.#problem ??= () => texts.theme.unknown;
    }
  }

  /** Follows the core's `theme.changed`. */
  follow(theme: Theme | null): void {
    if (theme === null) return;
    this.current = theme;
    this.#problem = null;
  }

  /**
   * Asks the core for `appearance`, keeping the plugin colours in use; the
   * theme changes once the core accepted it.
   */
  async select(appearance: Appearance): Promise<void> {
    if (this.busy) return;
    const theme: Theme = { pluginId: this.current?.pluginId ?? null, appearance };
    this.busy = true;
    this.#problem = null;
    try {
      const outcome = await this.#send({ type: "theme.select", theme });
      if (outcome.status === "rejected") this.#problem = () => texts.theme.refused;
      else this.current = theme;
    } catch {
      this.#problem = () => texts.theme.unreachable;
    } finally {
      this.busy = false;
    }
  }
}
