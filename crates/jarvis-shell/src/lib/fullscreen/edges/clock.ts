// The header's clock: the time and the date in Jarvis's language,
// formatted by `Intl`, never by hand.

import type { Clock } from "../../clock";
import { hudCatalogues } from "../../i18n";
import type { Lang } from "../../protocol/Lang";

/** The clock as the header shows it. */
export interface ClockText {
  /** Hours and minutes, `09:42`. */
  time: string;
  /** Week day, day and month, capitalized as a heading: `Mardi 1 décembre`. */
  date: string;
  /** The minute, for `<time datetime>`: `2026-12-01T09:42`. */
  datetime: string;
}

/** Date formats by language, built once. */
const formats = new Map<
  Lang,
  { time: Intl.DateTimeFormat; date: Intl.DateTimeFormat; day: Intl.DateTimeFormat; dayOfYear: Intl.DateTimeFormat; degrees: Intl.NumberFormat }
>();

function formatsOf(lang: Lang) {
  let found = formats.get(lang);
  if (found === undefined) {
    // The locale the catalogue names, as every other date of the HUD.
    const tag = hudCatalogues.format(lang, "locale");
    found = {
      time: new Intl.DateTimeFormat(tag, { hour: "2-digit", minute: "2-digit", hourCycle: "h23" }),
      date: new Intl.DateTimeFormat(tag, { weekday: "long", day: "numeric", month: "long" }),
      day: new Intl.DateTimeFormat(tag, { weekday: "short", day: "numeric", month: "short" }),
      dayOfYear: new Intl.DateTimeFormat(tag, { weekday: "short", day: "numeric", month: "short", year: "numeric" }),
      degrees: new Intl.NumberFormat(tag, { style: "unit", unit: "celsius" }),
    };
    formats.set(lang, found);
  }
  return found;
}

/** Formats `ms` (machine time) in the machine's time zone, in `lang`. */
export function formatClock(ms: number, lang: Lang): ClockText {
  const at = new Date(ms);
  const format = formatsOf(lang);
  const time = format.time.format(at);
  const date = format.date.format(at);
  const pad = (n: number) => String(n).padStart(2, "0");
  const datetime = `${at.getFullYear()}-${pad(at.getMonth() + 1)}-${pad(at.getDate())}T${pad(at.getHours())}:${pad(at.getMinutes())}`;
  return { time, date: date.charAt(0).toLocaleUpperCase(lang) + date.slice(1), datetime };
}

/**
 * The time of what comes next: `10:30` when it is today at `now`, else with
 * its day, and its year when that differs too.
 */
export function formatUpcoming(ms: number, now: number, lang: Lang): string {
  const at = new Date(ms);
  const today = new Date(now);
  const format = formatsOf(lang);
  const time = format.time.format(at);
  if (at.toDateString() === today.toDateString()) return time;
  const day = at.getFullYear() === today.getFullYear() ? format.day : format.dayOfYear;
  return `${day.format(at)} ${time}`;
}

/** `degrees` Celsius as `lang` writes them, `4 °C`. */
export function formatDegrees(degrees: number, lang: Lang): string {
  return formatsOf(lang).degrees.format(degrees);
}

/** Milliseconds from `ms` to the next minute, when the clock must change. */
export function untilNextMinute(ms: number): number {
  return 60_000 - (ms % 60_000);
}

/** The machine's own time: the header's clock outside the demo. */
export const machineClock: Clock = { now: () => Date.now() };
