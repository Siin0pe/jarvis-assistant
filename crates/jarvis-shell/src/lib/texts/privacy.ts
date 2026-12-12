// What leaves this computer (ADR-0067): the list of online
// rights, shared by « Confidentialité », « Fonctions » and the
// welcome step, and the note a plugin picks for each popup.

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

/** The settings' « Confidentialité » page, and the welcome step's lead. */
export const privacyTexts = {
  outTitle: "Ce qui sort de cet ordinateur",
  /** Until the core answered. */
  loading: "Lecture…",
  outLead: "Passent par internet : la recherche web, la mise à jour, l'e-mail et l'agenda.",
  /** The lead when the active profile's model is not on this computer. */
  outLeadRemote: "Passent par internet : tes demandes, vers le modèle ci-dessous, puis la recherche web, la mise à jour, l'e-mail et l'agenda.",
  modelLocal: (address: string) => `Le modèle tourne ici (${address}).`,
  modelRemote: (address: string) => `Le modèle tourne hors de cet ordinateur, à ${address} : tes demandes y partent.`,
  modelUnknown: "Jarvis n'a pas pu lire le modèle utilisé.",
  pluginsUnknown: "Jarvis n'a pas pu lire la liste des fonctions.",
  /** Beside a plugin that may go online; one that stays here is not listed. */
  pluginNetwork: "Passe par internet, sur demande",
  whereTitle: "Où sont tes données",
  whereLead: "Dossier des données :",
  whereUnknown: "Jarvis n'a pas pu lire le dossier des données.",
  files: [
    ["config.toml", "réglages et modèle choisi"],
    ["permissions.toml", "autorisations"],
    ["jarvis.db", "conversations et souvenirs"],
    ["plugins", "données de chaque fonction"],
    ["models", "modèles"],
    ["wakeword", "ton modèle de réveil, appris sur ta voix"],
    ["logs", "journaux"],
  ] as const,
  secrets: "Mots de passe et jetons : dans le coffre du système.",
  logsTitle: "Journaux",
  logsRotation: "Dans logs : un nouveau fichier tous les 10 Mo, les 5 derniers gardés.",
  logsContent: "Sans mot de passe, jeton, ni contenu de tes demandes, fichiers ou e-mails.",
  eraseTitle: "Effacer",
  memories: "Souvenirs",
  memoriesOpen: "Ouvrir Écoute et mémoire",
  conversations: "Conversations",
  conversationsOpen: "Ouvrir l'historique",
} as const;
