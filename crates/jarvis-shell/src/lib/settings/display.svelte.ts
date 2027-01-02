// The choices of « Affichage » (ADR-0247): `CoreSettings::display` (the mode
// of the main window, its screen, its resolution, its size), the footer's
// measurements and the side of the functions' icons. One change at
// a time, sent whole with `settings.update` at the revision read last, shown
// until the core reports a newer one; the settings are read again after it,
// before the next change can go. A refusal leaves what the core holds.

import type { Send } from "../bridge/send";
import type { CoreSettings } from "../protocol/CoreSettings";
import type { DisplaySettings } from "../protocol/DisplaySettings";
import type { PixelSize } from "../protocol/PixelSize";
import type { PluginId } from "../protocol/PluginId";
import type { ScreenInfo } from "../protocol/ScreenInfo";
import { texts } from "../texts";
import type { SelectOption } from "../ui/Select.svelte";
import { SettingChoice } from "./choice.svelte";

/** A setting of the section: one row each; a line source has its own row. */
export type DisplayField = keyof DisplaySettings | keyof Placement | `home:${PluginId}`;

/** The settings of « Affichage » that `CoreSettings` holds beside `display`. */
type Placement = Pick<CoreSettings, "functionBar" | "showTelemetry">;

type DisplayChange = Partial<Placement> & { display?: Partial<DisplaySettings> };

/** The value of the choice that follows the system or Jarvis (`null` in the settings). */
export const FOLLOWS = "";

/** What `display.screens` answered. */
export interface Screens {
  screens: ScreenInfo[];
  placeable: boolean;
}

/** The settings shown and their changes; `followed` reads the core's last `settings.changed`. */
export class DisplayChoice {
  readonly #choice: SettingChoice<DisplayField, DisplayChange>;

  constructor(send: Send, followed: () => CoreSettings | null) {
    this.#choice = new SettingChoice<DisplayField, DisplayChange>(
      send,
      followed,
      (shown, { display, ...placed }) => ({ ...shown, ...placed, display: { ...shown.display, ...display } }),
      texts.display.refused,
    );
  }

  /** Whether a change is on its way. */
  get busy(): boolean {
    return this.#choice.busy;
  }

  /** Whether the settings could not be read. */
  get failed(): boolean {
    return this.#choice.failed;
  }

  /** The core's settings to show; `null` until they are known. */
  get settings(): CoreSettings | null {
    return this.#choice.shown;
  }

  /** The display settings to show; `null` until they are known. */
  get shown(): DisplaySettings | null {
    return this.#choice.shown?.display ?? null;
  }

  /** Why the last change was not taken, and the row it was made on. */
  get problem(): { field: DisplayField; text: string } | null {
    return this.#choice.problem;
  }

  /** Drops the last refusal, when the view moved past what asked for it. */
  clearProblem(): void {
    this.#choice.clearProblem();
  }

  /** Reads the settings; a failure is told only while none are known. */
  load(): Promise<void> {
    return this.#choice.load();
  }

  /** Sends `change`, made on the row of `field`; a change asked meanwhile follows it at the revision it made. */
  async choose(field: DisplayField, change: Partial<DisplaySettings>): Promise<void> {
    await this.#choice.choose(field, { display: change });
  }

  /** As `choose`, for a setting beside `display`. */
  async place(field: keyof Placement, change: Partial<Placement>): Promise<void> {
    await this.#choice.choose(field, change);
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

/** The screens to choose from, numbered from left to right, a chosen one that is not found last. */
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
    ...(known ? [] : [{ value: chosen, label: words.missing }]),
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

/** "1920 × 1080", on one line. */
export function sizeLabel({ width, height }: PixelSize): string {
  return `${width}\u00a0×\u00a0${height}`;
}
