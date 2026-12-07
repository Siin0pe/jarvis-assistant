// The footer's telemetry (JAR-145, EF-13): graphics memory, speed and
// context, read from the last `telemetry.tick`. A value the core does not
// know is « — », never 0.

import type { Lang } from "../../protocol/Lang";
import type { Telemetry } from "../../stores/hud";
import { texts } from "../../texts";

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

const MIB_PER_GIB = 1024;

/** Number formats by language, built once: a tick comes every second. */
const formats = new Map<Lang, { decimal: Intl.NumberFormat; whole: Intl.NumberFormat }>();

function formatsOf(lang: Lang) {
  let found = formats.get(lang);
  if (found === undefined) {
    found = {
      decimal: new Intl.NumberFormat(lang, { maximumFractionDigits: 1 }),
      whole: new Intl.NumberFormat(lang, { maximumFractionDigits: 0 }),
    };
    formats.set(lang, found);
  }
  return found;
}

/** Formats `tick` in `lang`; every figure is unknown before the first tick. */
export function formatTelemetry(tick: Telemetry | null, lang: Lang): TelemetryText {
  if (tick === null) return { memory: UNKNOWN, speed: UNKNOWN, context: UNKNOWN };
  const { decimal, whole } = formatsOf(lang);
  const { units } = texts.telemetry;
  const known = (value: number | null, format: Intl.NumberFormat) =>
    value === null || !Number.isFinite(value) ? UNKNOWN : format.format(value);
  const withUnit = (text: string, unit: string) => (text === UNKNOWN ? UNKNOWN : `${text} ${unit}`);
  const gib = (mib: number | null) => known(mib === null ? null : mib / MIB_PER_GIB, decimal);

  const used = gib(tick.vramUsedMib);
  const total = gib(tick.vramTotalMib);
  return {
    memory: used === UNKNOWN && total === UNKNOWN ? UNKNOWN : `${used} / ${total} ${units.gigabytes}`,
    speed: withUnit(known(tick.tokensPerSecond, whole), units.tokensPerSecond),
    context: `${known(tick.contextUsedTokens, whole)} / ${known(tick.contextMaxTokens, whole)}`,
  };
}
