// The history's dates (JAR-156): conversations grouped by the day of their
// last activity, on the machine's calendar, and their times written as the
// mockup writes them (« 9 h 42 »). Days and months come from `Intl`.

import { LOCALE, texts } from "../texts";

/** The items of one day, newest first. */
export interface DayGroup<T> {
  /** The day, `YYYY-MM-DD` on the local calendar: a stable key. */
  key: string;
  /** « Aujourd'hui », « Hier », or the date. */
  label: string;
  items: T[];
}

// Built once: a formatter costs far more to build than to use.
const dateThisYear = new Intl.DateTimeFormat(LOCALE, { weekday: "long", day: "numeric", month: "long" });
const dateOtherYear = new Intl.DateTimeFormat(LOCALE, { weekday: "long", day: "numeric", month: "long", year: "numeric" });
const time = new Intl.DateTimeFormat(LOCALE, { hour: "numeric", minute: "2-digit", hourCycle: "h23" });

/** The local calendar day of `ms`, as `YYYY-MM-DD`. */
export function dayKey(ms: number): string {
  const date = new Date(ms);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

/**
 * The name of the day of `ms`, seen at `nowMs`: « Aujourd'hui », « Hier »,
 * else the weekday and date (« Samedi 5 décembre »), with the year when it
 * is not this year's. Calendar days, not 24-hour spans: a conversation at
 * 23 h 50 is « Hier » at 0 h 10.
 */
export function dayLabel(ms: number, nowMs: number): string {
  const key = dayKey(ms);
  const now = new Date(nowMs);
  if (key === dayKey(nowMs)) return texts.history.today;
  const yesterday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1);
  if (key === dayKey(yesterday.getTime())) return texts.history.yesterday;
  const sameYear = new Date(ms).getFullYear() === now.getFullYear();
  const date = (sameYear ? dateThisYear : dateOtherYear)
    .formatToParts(ms)
    .map((part) => (part.type === "day" ? texts.history.dayOfMonth(part.value) : part.value))
    .join("");
  return date.charAt(0).toLocaleUpperCase(LOCALE) + date.slice(1);
}

/** The time of day of `ms`, in the user's words: « 9 h 42 ». */
export function timeLabel(ms: number): string {
  const parts = time.formatToParts(ms);
  const hour = parts.find((p) => p.type === "hour")?.value ?? "";
  const minute = parts.find((p) => p.type === "minute")?.value ?? "";
  // `Intl` writes « 09 » in French; the mockup writes « 9 h 42 ».
  return texts.history.time(String(Number(hour)), minute);
}

/** When `ms` was, seen at `nowMs`: « Aujourd'hui à 9 h 42 ». */
export function whenLabel(ms: number, nowMs: number): string {
  return texts.history.when(dayLabel(ms, nowMs), timeLabel(ms));
}

/**
 * Groups `items` by the local day of `at(item)`, in the order the days first
 * appear: the history lists newest first, so the groups are too.
 */
export function groupByDay<T>(items: readonly T[], at: (item: T) => number, nowMs: number): DayGroup<T>[] {
  const groups = new Map<string, DayGroup<T>>();
  for (const item of items) {
    const ms = at(item);
    const key = dayKey(ms);
    let group = groups.get(key);
    if (group === undefined) {
      group = { key, label: dayLabel(ms, nowMs), items: [] };
      groups.set(key, group);
    }
    group.items.push(item);
  }
  return [...groups.values()];
}
