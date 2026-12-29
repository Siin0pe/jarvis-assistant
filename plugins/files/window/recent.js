// What the files' window reads and the words it shows: `files.recent`'s
// changes, and each one as a line of the list. Kept apart from the page so
// the HUD's tests read it.

import { translator } from "./jarvis-texts.js";
import catalogues from "./texts.js";

/**
 * @typedef {"write" | "rename" | "move" | "delete"} Action
 * @typedef {{ at: number, action: Action, path: string, to?: string }} Change
 */

const ACTIONS = ["write", "rename", "move", "delete"];

/**
 * The changes of `files.recent`'s text, newest first; a change of an unknown
 * kind or without a path is left out.
 * @param {string} text
 * @returns {Change[]}
 */
export function parseRecent(text) {
  /** @type {unknown} */
  let read;
  try {
    read = JSON.parse(text);
  } catch {
    return [];
  }
  const changes = /** @type {{ changes?: unknown }} */ (read ?? {}).changes;
  if (!Array.isArray(changes)) return [];
  return changes.filter(
    (change) =>
      typeof change === "object" &&
      change !== null &&
      ACTIONS.includes(change.action) &&
      typeof change.path === "string" &&
      typeof change.at === "number" &&
      (change.to === undefined || typeof change.to === "string"),
  );
}

/**
 * The last part of a path, and the folder that holds it.
 * @param {string} path
 * @returns {{ name: string, folder: string }}
 */
export function split(path) {
  const cut = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  if (cut < 0) return { name: path, folder: "" };
  return { name: path.slice(cut + 1), folder: path.slice(0, cut) || path.slice(0, cut + 1) };
}

/**
 * The window's words in `lang`, from the plugin's catalogues; English for any
 * language it does not have.
 * @param {string} lang
 */
export function words(lang) {
  const t = translator(catalogues, lang);
  return {
    lang: t.lang,
    title: t("window-title"),
    listTitle: t("window-list-title"),
    loading: t("window-loading"),
    failed: t("window-failed"),
    empty: t("window-empty"),
    read: t("window-read"),
    foldersTitle: t("window-folders-title"),
    foldersText: t("window-folders-text"),
    folders: t("window-folders"),
    actions: {
      write: t("window-action-write"),
      rename: t("window-action-rename"),
      move: t("window-action-move"),
      delete: t("window-action-delete"),
    },
  };
}

/**
 * A change as the list shows it: what was done to which file, and where and
 * when.
 * @param {Change} change
 * @param {ReturnType<typeof words>} w
 * @returns {{ what: string, where: string }}
 */
export function describe(change, w) {
  const from = split(change.path);
  const to = change.to === undefined ? null : split(change.to);
  const action = w.actions[change.action];
  let what = `${action} · ${from.name}`;
  let folder = from.folder;
  if (to !== null && change.action === "rename") what = `${action} · ${from.name} → ${to.name}`;
  else if (to !== null) folder = `${from.folder} → ${to.folder}`;
  const when = new Intl.DateTimeFormat(w.lang, { dateStyle: "medium", timeStyle: "short" }).format(
    new Date(change.at * 1000),
  );
  return { what, where: folder === "" ? when : `${folder} · ${when}` };
}
