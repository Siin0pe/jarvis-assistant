// The choices of « Affichage » (`CoreSettings::display`, ADR-0129): the mode
// of the main window, its screen, its resolution and its size. One change at
// a time, sent whole with `settings.update` at the revision read last, shown
// until the core reports a newer one; the settings are read again after it,
// before the next change can go. A refusal leaves what the core holds.

import type { Send } from "../bridge/send";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { CoreSettings } from "../protocol/CoreSettings";
import type { DisplaySettings } from "../protocol/DisplaySettings";
import type { PixelSize } from "../protocol/PixelSize";
import type { ScreenInfo } from "../protocol/ScreenInfo";
import { texts } from "../texts";
import type { SelectOption } from "../ui/Select.svelte";
import { newest } from "./revision";

/** A setting of the section: one row each. */
export type DisplayField = keyof DisplaySettings;

/** The value of the choice that follows the system or Jarvis (`null` in the settings). */
export const FOLLOWS = "";

/** What `display.screens` answered. */
export interface Screens {
  screens: ScreenInfo[];
  placeable: boolean;
}

/** The settings shown and their changes; `followed` reads the core's last `settings.changed`. */
export class DisplayChoice {
  #read: CoreSettings | null = $state(null);
  /** The settings sent and accepted, shown until the core reports a newer revision. */
  #asked: { display: DisplaySettings; revision: number } | null = $state(null);
  readonly #core: CoreSettings | null = $derived.by(() => newest(this.#read, this.followed()));

  /** Whether a change is on its way. */
  busy = $state(false);
  /** Whether the settings could not be read. */
  failed = $state(false);
  /** Why the last change was not taken, and the row it was made on. */
  problem: { field: DisplayField; text: string } | null = $state(null);

  /** The settings to show; `null` until they are known. */
  readonly shown: DisplaySettings | null = $derived.by(() => {
    if (this.#core === null) return null;
    const asked = this.#asked;
    return asked !== null && this.#core.revision <= asked.revision ? asked.display : this.#core.display;
  });

  constructor(
    private readonly send: Send,
    private readonly followed: () => CoreSettings | null,
  ) {}

  /** Reads the settings; a failure is told only while none are known. */
  async load(): Promise<void> {
    try {
      const outcome = await this.send({ type: "settings.get" });
      if (outcome.status === "settings") this.#read = outcome.settings;
    } catch (e: unknown) {
      console.warn("the settings could not be read", e);
    }
    this.failed = this.#core === null;
  }

  /** Sends `change`, made on the row of `field`; ignored while another is on its way. */
  async choose(field: DisplayField, change: Partial<DisplaySettings>): Promise<void> {
    const [core, shown] = [this.#core, this.shown];
    if (core === null || shown === null || this.busy) return;
    this.busy = true;
    this.problem = null;
    const display = { ...shown, ...change };
    let outcome: CommandOutcome | null = null;
    try {
      outcome = await this.send({ type: "settings.update", settings: { ...core, display } });
    } catch (e: unknown) {
      console.warn("the display settings did not reach the core", e);
    }
    if (outcome?.status === "accepted") {
      this.#asked = { display, revision: core.revision };
      await this.load();
    } else if (outcome === null) {
      this.problem = { field, text: texts.display.refused.unreachable };
    } else if (outcome.status === "rejected" && outcome.error.code === "conflict") {
      this.problem = { field, text: texts.display.refused.conflict };
      await this.load();
    } else {
      this.problem = { field, text: texts.display.refused.other };
    }
    this.busy = false;
  }
}

/**
 * The value of the screen's list for the setting `chosen`: the primary
 * screen has one entry, whether it is followed or chosen by its name.
 */
export function screenValue(screens: readonly ScreenInfo[], chosen: string | null): string {
  if (chosen === null || screens.some((s) => s.primary && s.id === chosen)) return FOLLOWS;
  return chosen;
}

/** The screens to choose from, numbered from left to right, a chosen one that is unplugged last. */
export function screenOptions(screens: readonly ScreenInfo[], chosen: string | null): SelectOption<string>[] {
  const words = texts.display.screen;
  const primary = screens.find((s) => s.primary);
  const others = screens.flatMap((s, i) =>
    s.primary ? [] : [{ value: s.id, label: words.numbered(i + 1, sizeLabel(s.size)) }],
  );
  const known = chosen === null || screens.some((s) => s.id === chosen);
  return [
    { value: FOLLOWS, label: words.primary(primary === undefined ? null : sizeLabel(primary.size)) },
    ...others,
    ...(known ? [] : [{ value: chosen, label: words.unplugged }]),
  ];
}

/** The list of `sizes` after `follows`, with `chosen` even when this screen does not offer it. */
export function sizeOptions(
  follows: string,
  sizes: readonly PixelSize[],
  chosen: PixelSize | null,
): SelectOption<string>[] {
  const listed = chosen === null || sizes.some((s) => sizeValue(s) === sizeValue(chosen));
  return [
    { value: FOLLOWS, label: follows },
    ...(listed ? sizes : [chosen, ...sizes]).map((s) => ({ value: sizeValue(s), label: sizeLabel(s) })),
  ];
}

/** The value of `size` in a list. */
export function sizeValue(size: PixelSize | null): string {
  return size === null ? FOLLOWS : `${size.width}x${size.height}`;
}

/** The size a list's `value` stands for; `null` follows the screen. */
export function sizeOf(value: string): PixelSize | null {
  const [width, height] = value.split("x").map(Number);
  return width > 0 && height > 0 ? { width, height } : null;
}

/** « 1920 × 1080 », on one line. */
export function sizeLabel({ width, height }: PixelSize): string {
  return `${width}\u00a0×\u00a0${height}`;
}
