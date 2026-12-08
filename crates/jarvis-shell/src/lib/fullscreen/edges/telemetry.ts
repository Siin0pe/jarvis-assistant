// The footer's telemetry (JAR-145, JAR-195, EF-13): processor, graphics
// card, speed, memory, first token and context, read from the last
// `telemetry.tick`, with the curves of its last minute. A value the core does
// not know is « — », never 0, and leaves a hole in its curve.

import type { Lang } from "../../protocol/Lang";
import { HISTORY_MS, type Reading, type Telemetry } from "../../stores/hud";
import { texts } from "../../texts";

/** Shown for a value the core did not give. */
export const UNKNOWN = "—";

/** The figures, formatted, without their labels. */
export interface TelemetryText {
  /** Processor load of the whole machine: `12 %`. */
  cpu: string;
  /** Graphics card load: `64 %`. */
  gpu: string;
  /** Generation speed, live while an answer is written: `38 tk/s`. */
  speed: string;
  /** Graphics memory used and available, in GB: `14,2 / 24 Go`. */
  memory: string;
  /** First token of the last answer: `0,4 s`. */
  firstToken: string;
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
  if (tick === null) {
    return { cpu: UNKNOWN, gpu: UNKNOWN, speed: UNKNOWN, memory: UNKNOWN, firstToken: UNKNOWN, context: UNKNOWN };
  }
  const { decimal, whole } = formatsOf(lang);
  const { units } = texts.telemetry;
  const known = (value: number | null, format: Intl.NumberFormat) =>
    value === null || !Number.isFinite(value) ? UNKNOWN : format.format(value);
  const withUnit = (text: string, unit: string) => (text === UNKNOWN ? UNKNOWN : `${text} ${unit}`);
  const gib = (mib: number | null) => known(mib === null ? null : mib / MIB_PER_GIB, decimal);

  const used = gib(tick.vramUsedMib);
  const total = gib(tick.vramTotalMib);
  const percent = (value: number | null) => withUnit(known(value, whole), units.percent);
  const firstToken = tick.lastFirstTokenMs === null ? null : tick.lastFirstTokenMs / 1000;
  return {
    cpu: percent(tick.cpuPercent),
    gpu: percent(tick.gpuPercent),
    firstToken: withUnit(known(firstToken, decimal), units.seconds),
    memory: used === UNKNOWN && total === UNKNOWN ? UNKNOWN : `${used} / ${total} ${units.gigabytes}`,
    speed: withUnit(known(tick.tokensPerSecond, whole), units.tokensPerSecond),
    context: `${known(tick.contextUsedTokens, whole)} / ${known(tick.contextMaxTokens, whole)}`,
  };
}

/** A curve's size, in CSS pixels. */
export const SPARK = { width: 48, height: 14 } as const;

/** Two ticks further apart than this are not joined: one is missing. */
const HOLE_MS = 2_000;

/**
 * The SVG path of one value over the last `HISTORY_MS`, the newest reading at
 * the right edge, 0 at the bottom and `max` at the top. An unknown value or a
 * missing tick breaks the line; a reading alone is a dot.
 */
export function sparkPath(history: readonly Reading[], value: (reading: Reading) => number | null, max: number): string {
  const now = history.at(-1)?.atMs ?? 0;
  const top = max > 0 ? max : 1;
  let path = "";
  let previous: number | null = null;
  for (const reading of history) {
    const read = value(reading);
    if (read === null || !Number.isFinite(read)) {
      previous = null;
      continue;
    }
    const x = SPARK.width * (1 - (now - reading.atMs) / HISTORY_MS);
    // Half a pixel in from each edge, so the stroke is not cut there.
    const y = SPARK.height - 0.5 - (SPARK.height - 1) * Math.min(Math.max(read / top, 0), 1);
    const point = `${x.toFixed(1)} ${y.toFixed(1)}`;
    const joined = previous !== null && reading.atMs - previous <= HOLE_MS;
    path += joined ? `L${point}` : `M${point}h0`;
    previous = reading.atMs;
  }
  return path;
}
