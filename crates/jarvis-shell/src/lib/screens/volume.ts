// A size shown by the first launch and the journey (JAR-158, JAR-264):
// gigabytes with one decimal, as the mockup writes them (« 8,1 Go »).

import { texts } from "../texts";

const gigabytes = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 1 });

/** « 8,1 Go »: a number of bytes as the mockup writes a size. */
export function volumeText(bytes: number): string {
  return `${gigabytes.format(bytes / 1_000_000_000)} ${texts.telemetry.units.gigabytes}`;
}
