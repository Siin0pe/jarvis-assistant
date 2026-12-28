// What the files' window reads and the words it shows: `files.recent`'s
// changes, and each one as a line of the list. Kept apart from the page so
// the HUD's tests read it.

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

const FR = {
  lang: "fr",
  title: "Fichiers",
  listTitle: "Derniers changements",
  loading: "Lecture des derniers changements…",
  failed: "Jarvis n'a pas pu lire ses derniers changements.",
  empty: "Jarvis n'a encore rien changé dans tes fichiers.",
  read: "Lire les derniers changements de fichiers",
  foldersTitle: "Dossiers",
  foldersText: "Choisis dans Confidentialité les dossiers que Jarvis peut lire et changer.",
  folders: "Ouvrir Confidentialité",
  /** @type {Record<Action, string>} */
  actions: { write: "Écrit", rename: "Renommé", move: "Déplacé", delete: "Supprimé" },
};

/** @type {typeof FR} */
const EN = {
  lang: "en",
  title: "Files",
  listTitle: "Last changes",
  loading: "Reading the last changes…",
  failed: "Jarvis could not read its last changes.",
  empty: "Jarvis has not changed any of your files yet.",
  read: "Read the last changes to files",
  foldersTitle: "Folders",
  foldersText: "Choose in Privacy the folders Jarvis may read and change.",
  folders: "Open Privacy",
  actions: { write: "Written", rename: "Renamed", move: "Moved", delete: "Deleted" },
};

/** @type {Record<string, typeof FR>} */
const WORDS = { fr: FR, en: EN };

/**
 * The window's words in `lang`: French, or English for any other language.
 * @param {string} lang
 */
export function words(lang) {
  return WORDS[lang.toLowerCase().slice(0, 2)] ?? EN;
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
