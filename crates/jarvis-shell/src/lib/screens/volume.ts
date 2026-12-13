// A size shown by the first launch and the journey:
// gigabytes with one decimal, as the mockup writes them (« 8,1 Go »).
// A model file's size counts in GiB, as the system's file manager shows it.

import { texts } from "../texts";

const gigabytes = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 1 });

/** « 8,1 Go »: a number of bytes as the mockup writes a size. */
export function volumeText(bytes: number): string {
  return `${gigabytes.format(bytes / 1_000_000_000)} ${texts.telemetry.units.gigabytes}`;
}

/**
 * « 14,9 Go »: a number of MiB in GiB, as the system's file manager shows
 * a file's size. A limit rounds down and a file's size up, so a file past
 * the limit never reads as small as it.
 */
export function mebibytesText(mib: number, round: "down" | "up" = "down"): string {
  const tenths = (round === "up" ? Math.ceil : Math.floor)((mib / 1024) * 10) / 10;
  return `${gigabytes.format(tenths)} ${texts.telemetry.units.gigabytes}`;
}
