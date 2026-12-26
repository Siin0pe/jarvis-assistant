// The reminders as the window shows them: read from `reminders.list`'s
// text, one line per reminder (`store.rs`, `list`), and the words of the
// window in French and in English.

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
 *   what: string, when: string, add: string, listTitle: string,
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

/** @type {{ fr: Words, en: Words }} */
const WORDS = {
  fr: {
    list: "Lister les rappels",
    create: (text) => `Créer le rappel « ${text} »`,
    done: (text) => `Marquer « ${text} » comme fait`,
    later: (text) => `Décaler « ${text} »`,
    doneButton: "Fait",
    hourButton: "Dans 1 h",
    tomorrowButton: "Demain",
    doneFor: (text) => `Marquer « ${text} » comme fait`,
    hourFor: (text) => `Décaler « ${text} » d'une heure`,
    tomorrowFor: (text) => `Décaler « ${text} » à demain`,
    what: "Rappel",
    when: "Quand",
    add: "Ajouter",
    listTitle: "Rappels à venir",
    none: "Aucun rappel à venir.",
    loading: "Lecture des rappels…",
    failed: "Jarvis n'a pas pu lire tes rappels.",
    refused: "Jarvis n'a pas pu faire ce changement.",
    missing: "Écris le rappel et choisis quand.",
    rung: "Déjà sonné",
    postponed: (when) => `Décalé à ${when}`,
    repeats: {
      once: "",
      "every day": "tous les jours",
      "every weekday": "en semaine",
      "every month": "tous les mois",
      "every year": "tous les ans",
    },
    every: (days) => `chaque ${days}`,
    days: {
      Monday: "lundi",
      Tuesday: "mardi",
      Wednesday: "mercredi",
      Thursday: "jeudi",
      Friday: "vendredi",
      Saturday: "samedi",
      Sunday: "dimanche",
    },
    locale: "fr-FR",
  },
  en: {
    list: "List the reminders",
    create: (text) => `Create the reminder "${text}"`,
    done: (text) => `Mark "${text}" as done`,
    later: (text) => `Postpone "${text}"`,
    doneButton: "Done",
    hourButton: "In 1 h",
    tomorrowButton: "Tomorrow",
    doneFor: (text) => `Mark "${text}" as done`,
    hourFor: (text) => `Postpone "${text}" by an hour`,
    tomorrowFor: (text) => `Postpone "${text}" to tomorrow`,
    what: "Reminder",
    when: "When",
    add: "Add",
    listTitle: "Upcoming reminders",
    none: "No upcoming reminder.",
    loading: "Reading the reminders…",
    failed: "Jarvis could not read your reminders.",
    refused: "Jarvis could not make this change.",
    missing: "Write the reminder and choose when.",
    rung: "Already rung",
    postponed: (when) => `Postponed to ${when}`,
    repeats: {
      once: "",
      "every day": "every day",
      "every weekday": "on weekdays",
      "every month": "every month",
      "every year": "every year",
    },
    every: (days) => `every ${days}`,
    days: {},
    locale: "en-GB",
  },
};

/**
 * The window's words in `lang`, French for any language it does not have.
 * @param {string} lang
 * @returns {Words}
 */
export function words(lang) {
  return lang === "en" ? WORDS.en : WORDS.fr;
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
