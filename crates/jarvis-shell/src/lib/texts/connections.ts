// « Fonctions »: the connections to services online, beside the plugins,
// their page and the window that adds one. Part of `texts`.

import type { ConnectionChange } from "../protocol/ConnectionChange";
import type { ConnectionFailure } from "../protocol/ConnectionFailure";
import type { ConnectionReading } from "../protocol/ConnectionReading";
import { UNREACHABLE } from "./shared";

export const connectionTexts = {
  connections: {
    /** What a connection is, first on its line in the list and on its page. */
    tag: "Connexion",
    add: "Ajouter une connexion",
    disconnected: "Déconnectée",
    authorizing: "En attente de ta connexion",
    connecting: "Connexion…",
    connected: "Connectée",
    /** While the sign-in page is open in the browser. */
    authorizingHint: "Termine la connexion dans ton navigateur.",
    failures: {
      unreachable: "Jarvis n'a pas pu joindre ce service.",
      not_mcp: "Cette adresse ne mène pas à un service compatible.",
      authorization_refused: "Connexion refusée.",
      authorization_timed_out: "La connexion a expiré.",
      authorization_unsupported: "Ce service ne laisse pas Jarvis se connecter.",
      client_missing: "Cette version de Jarvis ne peut pas se connecter à ce service.",
      browser_unavailable: "Jarvis n'a pas pu ouvrir ton navigateur.",
      vault_unavailable: "Jarvis n'a pas pu garder ta connexion dans le coffre du système.",
      tool_taken: "Un outil de ce service porte le nom d'un outil déjà installé.",
      timed_out: "Le service n'a pas répondu à temps.",
      lost: "La connexion a été perdue.",
    } satisfies Record<ConnectionFailure, string>,
    publisher: (name: string) => `Par ${name}`,
    address: "Adresse",
    connect: "Se connecter",
    retry: "Réessayer",
    reconnect: "Se reconnecter",
    disconnect: "Se déconnecter",
    remove: "Retirer",
    cancel: "Annuler",
    /** Removing a connection waits for this answer. */
    confirmRemove: (name: string) => `Retirer ${name} ? Ses outils partent avec elle.`,
    /** More tools than the model chooses among well, `manyToolsWarning`. */
    manyTools: (n: number) => `${n} outils, c'est beaucoup pour Jarvis : mets « Jamais » sur ceux qui ne te servent pas.`,
    /** A connection not connected has no tools to set yet. */
    toolsLater: "Ses outils apparaissent une fois connectée.",
    refused: {
      unknown: "Cette connexion n'existe plus.",
      unavailable: "Jarvis n'a pas pu enregistrer le changement.",
      other: "Le changement n'a pas pu se faire. Réessaie dans un instant.",
      unreachable: UNREACHABLE,
    },
    dialog: {
      title: "Ajouter une connexion",
      /** The servers Jarvis knows, each linked in one click. */
      known: "Lier ton compte",
      link: "Lier",
      linkNamed: (name: string) => `Lier ${name}`,
      reads: (what: string) => `Lit : ${what}.`,
      changes: (what: string) => `Avec ton accord : ${what}.`,
      other: "Un autre service",
      url: "Adresse du serveur",
      urlPlaceholder: "https://",
      read: "Lire",
      reading: "Lecture…",
      badUrl: "Écris une adresse complète qui commence par https://.",
      signIn: "Compte",
      /** The server asks no sign-in. */
      noSignIn: "Aucun compte demandé",
      /** The server asks a sign-in without naming who signs in. */
      unknownSignIn: "Non précisé",
      scopes: "Droits demandés",
      noScopes: "Non précisés",
      name: "Nom",
      publisher: "Éditeur (facultatif)",
      addAndConnect: "Ajouter et se connecter",
      adding: "Ajout…",
      exists: "Cette adresse est déjà ajoutée.",
      connectedTools: (n: number) => (n === 1 ? "Connectée : 1 outil." : `Connectée : ${n} outils.`),
      finish: "Terminer",
      close: "Fermer",
    },
    /** What a known server reads, after « Lit ». */
    reading: {
      events: "tes événements",
      calendars: "tes agendas",
      free_time: "tes disponibilités",
      mail: "tes mails",
      drafts: "tes brouillons",
      labels: "tes libellés",
      filters: "tes filtres",
    } satisfies Record<ConnectionReading, string>,
    /** What it changes, after « Avec ton accord ». */
    changing: {
      create_events: "créer un événement",
      update_events: "modifier un événement",
      answer_invitations: "répondre à une invitation",
      write_drafts: "écrire un brouillon",
      send_mail: "envoyer un mail, avec ton accord à chaque fois",
      label_mail: "classer un mail",
      create_filters: "créer un filtre",
      mark_spam: "signaler un spam",
      trash_mail: "mettre un mail à la corbeille",
    } satisfies Record<ConnectionChange, string>,
  },
} as const;
