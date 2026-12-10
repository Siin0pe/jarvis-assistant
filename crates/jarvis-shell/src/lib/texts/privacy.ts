// What leaves this computer (JAR-155, JAR-169; ADR-0067): the list of online
// rights, shared by « Confidentialité », « Fonctions » (JAR-234) and the
// welcome step (JAR-264), and the note a plugin picks for each popup.

import type { PrivacyNote } from "../protocol/PrivacyNote";

/**
 * What left the computer, one sentence per closed `PrivacyNote` of the
 * protocol (JAR-169, ADR-0067). A plugin picks the note; the HUD owns the
 * words, so no plugin can say « nothing left » itself.
 */
export const PRIVACY = {
  analyzed_locally_not_saved: "Image analysée sur cet ordinateur, non enregistrée.",
  only_query_sent:
    "Seule la recherche est sortie de cet ordinateur, vers le service de recherche. La réponse a été écrite en local.",
  nothing_sent: "Rien n'est sorti de cet ordinateur.",
  kept_undoable: "La modification reste annulable un moment, et une copie de l'ancienne version est gardée.",
} satisfies Record<PrivacyNote, string>;

/** The settings' « Confidentialité » page, and the welcome step's lead. */
export const privacyTexts = {
  outTitle: "Ce qui sort de cet ordinateur",
  outLead: "Seules la recherche web, la mise à jour, le mail et l'agenda passent par internet.",
  /** The lead when the active profile's model is not on this computer. */
  outLeadRemote: "Tes demandes partent au modèle ci-dessous ; à part lui, seules la recherche web, la mise à jour, le mail et l'agenda passent par internet.",
  modelLocal: (address: string) => `Le modèle tourne ici (${address}) : tes demandes ne partent pas en ligne.`,
  modelRemote: (address: string) => `Le modèle de ce profil est hors de cet ordinateur, à l'adresse ${address} : tes demandes y partent.`,
  modelUnknown: "Le profil du modèle n'a pas pu être lu.",
  voice: "L'écoute, la reconnaissance et la voix tournent ici.",
  pluginsMissing: "Le détail fonction par fonction arrive avec la liste des fonctions (JAR-154).",
  pluginNetwork: "Passe par internet, sur demande",
  pluginLocal: "Reste sur cet ordinateur",
  whereTitle: "Où sont tes données",
  whereLead: "Tout est dans un dossier, sur cet ordinateur :",
  whereUnknown: "Le dossier de données n'a pas pu être lu.",
  files: [
    ["config.toml", "réglages et profils du modèle"],
    ["permissions.toml", "autorisations"],
    ["jarvis.db", "conversations et souvenirs"],
    ["plugins", "données de chaque fonction"],
    ["models", "modèles"],
    ["wakeword", "ton modèle de réveil, appris sur ta voix"],
    ["logs", "journaux"],
  ] as const,
  secrets: "Mots de passe et jetons : dans le coffre de ton système, jamais en clair ni dans un fichier.",
  logsTitle: "Journaux",
  logsRotation: "Ce que Jarvis fait, pour comprendre une panne, dans logs : un nouveau fichier tous les 10 Mo, les 5 derniers gardés.",
  logsContent: "Jamais de mot de passe, de jeton, ni le contenu de tes demandes, de tes fichiers ou de tes mails.",
  eraseTitle: "Effacer",
  eraseLead: "Ce que Jarvis garde s'efface là où il le montre.",
  memories: "Souvenirs",
  memoriesHelp: "Oublier un souvenir, ou tous : dans Écoute et mémoire.",
  memoriesOpen: "Ouvrir Écoute et mémoire",
  conversations: "Conversations",
  conversationsHelp: "Supprimer une conversation : dans l'Historique.",
  conversationsOpen: "Ouvrir l'historique",
} as const;
