// The history's words, its days and its actions. Part of `texts` (JAR-284).

import type { SessionFailure } from "../history/session.svelte";
import type { ActionOutcome, TurnEnd } from "./vocabulary";

export const history = {
  history: {
    search: "Chercher",
    searchPlaceholder: "Chercher dans l'historique",
    /** What the search covers: `history.list`'s preview, nothing more. */
    searchScope: "Cherche dans le début de la première demande de chaque conversation.",
    today: "Aujourd'hui",
    yesterday: "Hier",
    /** A day of the month as French writes it: « 1er », then « 2 ». */
    dayOfMonth: (day: string) => (day === "1" ? "1er" : day),
    /** A time of day, from `Intl`'s hour and minute: « 9 h 42 ». */
    time: (hour: string, minute: string) => `${hour} h ${minute}`,
    /** When a conversation happened: « Aujourd'hui à 9 h 42 ». */
    when: (day: string, time: string) => `${day} à ${time}`,
    /** The model of a profile marked local. */
    localModel: "modèle sur cet ordinateur",
    /** The model of a profile Jarvis no longer has, or could not read. */
    namedModel: (name: string) => `modèle « ${name} »`,
    loading: "Chargement de l'historique…",
    loadingMore: "Chargement des conversations plus anciennes…",
    empty: "Aucune conversation pour l'instant. Elles s'afficheront ici après ta première demande.",
    noMatch: (query: string) => `Aucune première demande ne contient « ${query} ».`,
    unavailable: "L'historique ne peut pas être lu pour l'instant.",
    failed: "L'historique n'a pas pu être chargé.",
    moreFailed: "Les conversations plus anciennes n'ont pas pu être chargées.",
    retry: "Réessayer",
    sessionLoading: "Chargement de la conversation…",
    sessionUnknown: "Cette conversation n'existe plus.",
    sessionFailed: "Cette conversation n'a pas pu être chargée.",
    /** Shown beside the list when no conversation is open. */
    pick: "Choisis une conversation à gauche pour la relire.",
    /** The heading of a conversation whose first request is empty. */
    untitled: "Conversation sans demande",
    /** A call whose tool has no summary template: never its raw arguments. */
    tool: (name: string) => `Outil « ${name} »`,
    action: {
      done: "",
      agreed: ", avec ton accord",
      refused: ", refusé",
      notDone: ", non effectué",
      pending: ", interrompu",
    } satisfies Record<ActionOutcome, string>,
    actionsLabel: "Actions faites",
    end: {
      interrupted: "Réponse interrompue.",
      failed: "La réponse n'a pas abouti.",
      running: "Réponse en cours.",
    } satisfies Record<TurnEnd, string>,
    /** A notice Jarvis or a plugin said, recorded as the turn's input. */
    notice: "Annonce",
    resume: "Reprendre la conversation",
    export: "Exporter",
    delete: "Supprimer",
    /** Why « Exporter » is off: its format and place wait for the human's answer (JAR-157). */
    exportMissing: "L'export n'est pas encore disponible : son format reste à décider.",
    /** Asked before a conversation is deleted, with its number of exchanges. */
    deleteConfirm: (turns: number) =>
      `Supprimer cette conversation et ${turns === 1 ? "son échange" : `ses ${turns} échanges`} ? Ce n'est pas réversible.`,
    deleteConfirmed: "Supprimer définitivement",
    cancel: "Annuler",
    /** Why an action on the conversation failed. */
    actionFailed: {
      unknown: "Cette conversation n'existe plus.",
      unavailable: "L'historique ne peut pas être modifié pour l'instant.",
      failed: "Jarvis n'a pas pu le faire. Réessaie dans un instant.",
    } satisfies Record<SessionFailure, string>,
  },
} as const;
