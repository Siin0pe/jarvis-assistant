// The footer's telemetry (JAR-145, EF-13): graphics memory, speed and
// context, read from the last `telemetry.tick`. A value the core does not
// know is « — », never 0.

import type { Lang } from "../../protocol/Lang";
import type { Telemetry } from "../../stores/hud";

/** Shown for a value the core did not give. */
export const UNKNOWN = "—";

/** The three figures, formatted, without their labels. */
export interface TelemetryText {
  /** Graphics memory used and available, in GB: `14,2 / 24 Go`. */
  memory: string;
  /** Generation speed of the last answer: `38 tokens/s`. */
  speed: string;
  /** Context used and size, in tokens: `19 000 / 32 768`. */
  context: string;
}

/** Units, in the HUD's language (`texts.telemetry.units`). */
export interface Units {
  gigabytes: string;
  tokensPerSecond: string;
}

const MIB_PER_GIB = 1024;

/** Formats `tick` in `lang`; every figure is unknown before the first tick. */
export function formatTelemetry(tick: Telemetry | null, lang: Lang, units: Units): TelemetryText {
  const decimal = new Intl.NumberFormat(lang, { maximumFractionDigits: 1 });
  const whole = new Intl.NumberFormat(lang, { maximumFractionDigits: 0 });
  const known = (value: number | null | undefined, format: Intl.NumberFormat) =>
    value === null || value === undefined || !Number.isFinite(value) ? UNKNOWN : format.format(value);
  const gib = (mib: number | null | undefined) => (mib === null || mib === undefined ? null : mib / MIB_PER_GIB);

  const used = known(gib(tick?.vramUsedMib), decimal);
  const total = known(gib(tick?.vramTotalMib), decimal);
  const speed = known(tick?.tokensPerSecond, whole);
  return {
    memory: used === UNKNOWN && total === UNKNOWN ? UNKNOWN : `${used} / ${total} ${units.gigabytes}`,
    speed: speed === UNKNOWN ? UNKNOWN : `${speed} ${units.tokensPerSecond}`,
    context:
      tick === null ? UNKNOWN : `${known(tick.contextUsedTokens, whole)} / ${known(tick.contextMaxTokens, whole)}`,
  };
}
