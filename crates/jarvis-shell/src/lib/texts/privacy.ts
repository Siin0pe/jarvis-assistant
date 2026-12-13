// The note a plugin picks for each popup (ADR-0067), and the settings'
// « Confidentialité » page.

import type { PrivacyNote } from "../protocol/PrivacyNote";

/**
 * What left the computer, one line per closed `PrivacyNote` of the protocol
 * (ADR-0067), or `null` when nothing did: the popup then shows no
 * line. A plugin picks the note; the
 * HUD owns the words, so no plugin can say « nothing left » itself.
 */
export const PRIVACY: Record<PrivacyNote, string | null> = {
  analyzed_locally_not_saved: null,
  only_query_sent: "Seule la recherche est sortie, vers le service de recherche.",
  nothing_sent: null,
  kept_undoable: "Une copie de l'ancienne version est gardée.",
};

/** The settings' « Confidentialité » page: a switch, then where to erase and the folders to open. */
export const privacyTexts = {
  webSearch: "Recherche web",
  eraseTitle: "Effacer",
  memories: "Souvenirs",
  conversations: "Historique",
  foldersTitle: "Dossiers",
  dataFolder: "Données",
  logs: "Journaux",
  open: "Ouvrir",
  openFailed: "Jarvis n'a pas pu ouvrir le dossier.",
} as const;
