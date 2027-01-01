// The reminders as the window shows them: read from `reminders.list`'s
// text, one line per reminder (`store.rs`, `list`), and the words of the
// window, from the plugin's catalogues.

import { translator } from "./jarvis-texts.js";
import catalogues from "./texts.js";

/** `- <id>: « <text> » (<repeat>), <next>`, the text kept whole. */
const LINE = /^- ([^:\s]+): « (.*) » \(([^()]*)\), ((?:rings|postponed to|already rung).*)$/;

/** `2026-12-10 09:00 (UTC+01:00)`, an occurrence in the reminder's zone, after its
 * day when it is near (`today, `). */
const STAMP = /^(?:rings|postponed to) (?:today, |tomorrow, )?(\d{4})-(\d{2})-(\d{2}) (\d{2}):(\d{2})/;

/**
 * @typedef {{ y: number, m: number, d: number, h: number, min: number }} Stamp
 * @typedef {"due" | "postponed" | "rung"} Kind
 * @typedef {{ id: string, text: string, repeat: string, next: string,
 *   at: Stamp | null, kind: Kind }} Reminder
 * @typedef {(text: string) => string} Phrase
 * @typedef {{ list: string, create: Phrase, done: Phrase, later: Phrase,
 *   doneButton: string, hourButton: string, tomorrowButton: string,
 *   doneFor: Phrase, hourFor: Phrase, tomorrowFor: Phrase,
 *   what: string, when: string, add: string, newTitle: string, listTitle: string,
 *   none: string, loading: string, failed: string, refused: string, missing: string,
 *   rung: string, postponed: Phrase, repeats: Record<string, string>,
 *   every: Phrase, days: Record<string, string>, locale: string }} Words
 */

/**
 * The reminders of a `reminders.list` text; a line of another shape is
 * left out.
 * @param {string} text
 * @returns {Reminder[]}
 */
export function parseList(text) {
  const reminders = [];
  for (const line of text.split("\n")) {
    const found = LINE.exec(line.trim());
    if (found === null) continue;
    const [, id, said, repeat, next] = found;
    /** @type {Kind} */
    const kind = next === "already rung" ? "rung" : next.startsWith("postponed to ") ? "postponed" : "due";
    const stamp = STAMP.exec(next);
    const at =
      stamp === null
        ? null
        : { y: +stamp[1], m: +stamp[2], d: +stamp[3], h: +stamp[4], min: +stamp[5] };
    reminders.push({ id, text: said, repeat, next, at, kind });
  }
  return reminders;
}

/**
 * The window's words in `lang`, from the plugin's catalogues; English for any
 * language it does not have.
 * @param {string} lang
 * @returns {Words}
 */
export function words(lang) {
  const t = translator(catalogues, lang);
  return {
    list: t("window-list"),
    create: (text) => t("window-create", { text }),
    done: (text) => t("window-done", { text }),
    later: (text) => t("window-later", { text }),
    doneButton: t("window-done-button"),
    hourButton: t("window-hour-button"),
    tomorrowButton: t("window-tomorrow-button"),
    doneFor: (text) => t("window-done-for", { text }),
    hourFor: (text) => t("window-hour-for", { text }),
    tomorrowFor: (text) => t("window-tomorrow-for", { text }),
    what: t("window-what"),
    when: t("window-when"),
    add: t("window-add"),
    newTitle: t("window-new-title"),
    listTitle: t("window-list-title"),
    none: t("window-none"),
    loading: t("window-loading"),
    failed: t("window-failed"),
    refused: t("window-refused"),
    missing: t("window-missing"),
    rung: t("window-rung"),
    postponed: (when) => t("window-postponed", { when }),
    repeats: {
      once: "",
      "every day": t("window-repeat-day"),
      "every weekday": t("window-repeat-weekday"),
      "every month": t("window-repeat-month"),
      "every year": t("window-repeat-year"),
    },
    every: (days) => t("window-repeat-every", { days }),
    days: {
      Monday: t("window-day-monday"),
      Tuesday: t("window-day-tuesday"),
      Wednesday: t("window-day-wednesday"),
      Thursday: t("window-day-thursday"),
      Friday: t("window-day-friday"),
      Saturday: t("window-day-saturday"),
      Sunday: t("window-day-sunday"),
    },
    locale: t("window-locale"),
  };
}

/**
 * When the reminder comes next, as the user reads it.
 * @param {Reminder} reminder
 * @param {Words} w
 */
export function whenText(reminder, w) {
  if (reminder.kind === "rung") return w.rung;
  if (reminder.at === null) return "";
  const { y, m, d, h, min } = reminder.at;
  const date = new Date(y, m - 1, d, h, min);
  const day = new Intl.DateTimeFormat(w.locale, { weekday: "long", day: "numeric", month: "long" }).format(date);
  const time = `${String(h).padStart(2, "0")}:${String(min).padStart(2, "0")}`;
  const when = `${day}, ${time}`;
  return reminder.kind === "postponed" ? w.postponed(when) : when;
}

/**
 * How the reminder repeats, as the user reads it; empty for a single one.
 * @param {Reminder} reminder
 * @param {Words} w
 */
export function repeatText(reminder, w) {
  const known = w.repeats[reminder.repeat];
  if (known !== undefined) return known;
  if (reminder.repeat.startsWith("every ")) {
    const days = reminder.repeat
      .slice("every ".length)
      .split(", ")
      .map((day) => w.days[day] ?? day);
    return w.every(days.join(", "));
  }
  return reminder.repeat;
}

/**
 * The local date and time `minutes` after the reminder's next occurrence,
 * or after `now` for one already rung, as `reminders.update` reads it
 * (`2026-12-10T10:00`).
 * @param {Reminder} reminder
 * @param {number} minutes
 * @param {Date} now
 */
export function later(reminder, minutes, now) {
  const base =
    reminder.at === null || reminder.kind === "rung"
      ? now
      : new Date(reminder.at.y, reminder.at.m - 1, reminder.at.d, reminder.at.h, reminder.at.min);
  return localStamp(new Date(base.getTime() + minutes * 60_000));
}

/**
 * `date` as a local date and time without seconds.
 * @param {Date} date
 */
export function localStamp(date) {
  const two = (/** @type {number} */ n) => String(n).padStart(2, "0");
  return `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}T${two(date.getHours())}:${two(date.getMinutes())}`;
}
