// A size shown by the first launch and the journey:
// gigabytes with one decimal, as the mockup writes them (« 8,1 Go »).

import { numberFormat } from "../language.svelte";
import { texts } from "../texts";

const gigabytes = numberFormat({ maximumFractionDigits: 1 });

/** « 8,1 Go »: a number of bytes as the mockup writes a size. */
export function volumeText(bytes: number): string {
  return `${gigabytes().format(bytes / 1_000_000_000)} ${texts.telemetry.units.gigabytes}`;
}
