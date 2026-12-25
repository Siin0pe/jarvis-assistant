// « Fonctions »: the connections to services online, beside the plugins,
// their page and the window that adds one. Part of `texts`.

import type { CatalogueId } from "../protocol/CatalogueId";
import type { ConnectionChange } from "../protocol/ConnectionChange";
import type { ConnectionFailure } from "../protocol/ConnectionFailure";
import type { ConnectionReading } from "../protocol/ConnectionReading";
import type { ServerOrigin } from "../protocol/ServerOrigin";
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
      steps: "Étapes",
      trail: ["Service", "Droits", "Connexion", "Prêt"],
      field: "Nom du service ou adresse",
      placeholder: "Notion, Gmail, https://…",
      knownOne: "Service connu",
      knownMany: "Services connus",
      /** What each server of the catalogue opens, under its name. */
      summary: {
        google_calendar: "Tes événements et tes disponibilités",
        gmail: "Tes mails et tes brouillons",
        google_drive: "Tes fichiers et leurs contenus",
        google_sheets: "Tes tableaux et leurs cellules",
        google_docs: "Tes documents et leur texte",
        google_slides: "Tes présentations et leurs diapos",
      } satisfies Record<CatalogueId, string>,
      choose: "Choisir",
      added: "Déjà ajouté",
      enterAddress: "Entrée pour lire cette adresse.",
      enterName: (name: string) => `Entrée pour chercher « ${name} ».`,
      keys: "Flèches pour choisir, Entrée pour continuer, Échap pour fermer.",
      reading: "Je lis cette adresse…",
      stop: "Arrêter",
      badUrl: "Écris une adresse complète qui commence par https://.",
      searching: (name: string) => `Je cherche le serveur de « ${name} »…`,
      nothing: (name: string) => `Je n'ai rien trouvé de fiable pour « ${name} »`,
      nothingAdvice: "Vérifie le nom, ou colle l'adresse du serveur : elle est souvent dans l'aide du service, à « MCP ».",
      searchAgain: "Chercher à nouveau",
      serversFound: "Serveurs trouvés",
      official: "Serveur officiel : son adresse est bien celle du service",
      unofficial: "Serveur non officiel",
      beforeContinuing: "Vérifie avant de continuer",
      unofficialAdvice:
        "Quelqu'un d'autre que le service l'a mis en ligne. Il verra ce que tu lui demandes et ce que ton compte lui ouvre.",
      foundIn: "Trouvée dans",
      origins: {
        catalogue: "Le catalogue de Jarvis",
        registry: "Annuaire des serveurs MCP",
      } satisfies Record<ServerOrigin, string>,
      proceed: "Continuer",
      proceedAnyway: "Continuer quand même",
      searchOther: "Chercher autre chose",
      unreadAdvice: "Réessaie dans un instant.",
      readAgain: "Lire à nouveau",
      close: "Fermer",
      addedConnected: "Déjà ajouté et connecté",
      addedHint: "Tu peux changer ses autorisations ou le retirer sur sa page.",
      seePage: "Voir sa page",
      another: "Choisir un autre service",
      knownBy: (publisher: string) => `Service connu de Jarvis, par ${publisher}`,
      typed: "Adresse donnée par toi",
      jarvisReads: "Jarvis pourra lire",
      withApproval: "Avec ton accord",
      opens: "Ce que ça ouvre",
      opensText:
        "Jarvis pourra lire et modifier ce à quoi ton compte lui donne accès. Il te demandera avant d'utiliser chaque outil.",
      opensWithoutAccount:
        "Jarvis pourra lire et modifier ce que ce service lui ouvre. Il te demandera avant d'utiliser chaque outil.",
      name: "Nom",
      signIn: "Compte",
      yourAccount: (publisher: string) => `Ton compte ${publisher}`,
      /** The server asks no sign-in. */
      noSignIn: "Aucun compte demandé",
      /** The server asks a sign-in without naming who signs in. */
      unknownSignIn: "Non précisé",
      scopes: "Droits demandés",
      back: "Retour",
      adding: "Ajout…",
      exists: "Cette adresse est déjà ajoutée.",
      pageOpened: (who: string) =>
        `La page de ${who} vient de s'ouvrir. Ton mot de passe reste là-bas, Jarvis ne le voit pas.`,
      reopen: "Rouvrir la page",
      ready: "C'est prêt",
      forExample: "Tu peux demander, par exemple :",
      /** What « Essayer » sends, one request per known service. */
      examples: {
        google_calendar: "Qu'est-ce que j'ai demain ?",
        gmail: "J'ai reçu des e-mails importants aujourd'hui ?",
        google_drive: "Quels sont mes derniers fichiers dans Drive ?",
        google_sheets: "Comment te désigner un de mes tableaux Google Sheets ?",
        google_docs: "Comment te désigner un de mes documents Google Docs ?",
        google_slides: "Comment te désigner une de mes présentations Google Slides ?",
      } satisfies Record<CatalogueId, string>,
      quoted: (request: string) => `« ${request} »`,
      askAnything: (name: string) =>
        `Demande à Jarvis ce que tu veux faire avec ${name}. Il te demandera avant d'utiliser chaque outil.`,
      try: "Essayer",
      rightsLater: "Les autorisations se règlent dans Fonctions.",
      finish: "Terminer",
    },
    /** What to do when a server's address could not be read: nothing is added yet. */
    adviceBeforeAdding: {
      unreachable: "Vérifie ta connexion internet, puis réessaie.",
      not_mcp: "C'est peut-être celle du site. Essaie avec le nom du service, ou vérifie l'adresse dans son aide.",
      authorization_refused: "Réessaie dans un instant.",
      authorization_timed_out: "Réessaie dans un instant.",
      authorization_unsupported:
        "Tu n'y peux rien, et rien n'a été ajouté. Demande au service s'il accepte d'autres applications.",
      client_missing: "Installe la version officielle de Jarvis, puis réessaie.",
      browser_unavailable: "Réessaie dans un instant.",
      vault_unavailable: "Réessaie dans un instant.",
      tool_taken: "Réessaie dans un instant.",
      timed_out: "Réessaie dans un instant.",
      lost: "Réessaie dans un instant.",
    } satisfies Record<ConnectionFailure, string>,
    /** What to do after a connection that could not be made. */
    advice: {
      unreachable: "Vérifie ta connexion internet, puis réessaie.",
      not_mcp: "Vérifie l'adresse dans l'aide du service, puis retire cette connexion et ajoute la bonne.",
      authorization_refused:
        "Pour y arriver, réessaie et accepte la demande dans ton navigateur. Le service reste dans tes fonctions, déconnecté.",
      authorization_timed_out: "La page est restée ouverte trop longtemps. Réessaie : elle s'ouvrira de nouveau.",
      authorization_unsupported:
        "Tu n'y peux rien. Demande au service s'il accepte d'autres applications, ou retire-le de tes fonctions.",
      client_missing: "Installe la version officielle de Jarvis, puis réessaie.",
      browser_unavailable: "Choisis un navigateur par défaut sur ton ordinateur, puis réessaie.",
      vault_unavailable: "Déverrouille le coffre de ton système, puis réessaie.",
      tool_taken: "Désactive la fonction qui a un outil du même nom, puis réessaie.",
      timed_out: "Réessaie dans un instant.",
      lost: "Réessaie pour reprendre la connexion.",
    } satisfies Record<ConnectionFailure, string>,
    /** What a known server reads, after « Lit ». */
    reading: {
      events: "tes événements",
      calendars: "tes agendas",
      free_time: "tes disponibilités",
      mail: "tes mails",
      drafts: "tes brouillons",
      labels: "tes libellés",
      filters: "tes filtres",
      files: "tes fichiers et leur texte",
      spreadsheets: "tes tableaux et leurs cellules",
      documents: "tes documents et leur texte",
      presentations: "tes présentations et leurs diapos",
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
      trash_mail: "mettre un mail à la corbeille, avec ton accord à chaque fois",
      create_files: "créer ou copier un fichier",
      update_files: "renommer ou modifier un fichier créé par Jarvis",
      share_files: "partager un fichier créé par Jarvis, avec ton accord à chaque fois",
      trash_files: "mettre à la corbeille un fichier créé par Jarvis, avec ton accord à chaque fois",
      append_rows: "ajouter une ligne à un tableau",
      write_cells: "écrire dans des cellules",
      write_formulas: "écrire une formule, avec ton accord à chaque fois",
      clear_cells: "vider des cellules, avec ton accord à chaque fois",
      append_to_documents: "ajouter du texte à la fin d'un document",
      replace_in_documents: "remplacer un passage partout dans un document, avec ton accord à chaque fois",
      replace_in_presentations: "remplacer un passage partout dans une présentation, avec ton accord à chaque fois",
      add_slides: "ajouter une diapo avec un titre et un texte",
    } satisfies Record<ConnectionChange, string>,
  },
} as const;
