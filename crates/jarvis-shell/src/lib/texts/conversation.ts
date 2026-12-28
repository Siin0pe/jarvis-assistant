// What a conversation shows: the approval card, the answer, the keyboard
// entry, and the popups a plugin shows. Part of `texts`.

import type { CatalogueId } from "../protocol/CatalogueId";
import type { DiffLine } from "../protocol/DiffLine";
import type { LookMode } from "../protocol/LookMode";
import { PRIVACY } from "./privacy";
import { PAUSE_LISTENING, UNREACHABLE } from "./shared";

export const conversation = {
  approval: {
    /** The card's kicker (mockup 02). */
    waiting: "J'attends ta réponse",
    run: "Lancer",
    no: "Non",
    /** On a card that links an account (ADR-0134), in place of « Lancer » and « Non ». */
    link: {
      gmail: "Lier ma boîte",
      google_calendar: "Lier mon agenda",
      google_drive: "Lier mon Drive",
      google_sheets: "Lier mes tableaux",
      google_docs: "Lier mes documents",
      google_slides: "Lier mes présentations",
    } satisfies Record<CatalogueId, string>,
    notNow: "Pas maintenant",
    /** « Toujours », for the whole tool, as in « Fonctions » (ADR-0084). */
    alwaysTool: "Toujours pour cet outil",
    /** Before the folder a call acts in. */
    folder: "Dans",
    /** ADR-0030's warning; the sources follow. */
    untrusted: (sources: string) =>
      `Cette étape suit ${sources} : vérifie que c'est bien ta demande.`,
    voiceBoth: "Tu peux aussi dire « oui » ou « non ».",
    voiceNo: "Tu peux aussi dire « non » ; « oui » se donne ici.",
    keysRun: "Entrée pour lancer, Échap pour refuser",
    keysNo: "Échap pour refuser",
    /** Shown when the core did not take the answer. */
    refused: "La réponse n'a pas été prise. Réessaie dans un instant.",
    /** Shown when the answer could not reach the core. */
    unsent: "Jarvis n'a pas reçu ta réponse.",
  },
  answer: {
    /** The answer's scrolling region, read by a screen reader. */
    region: "Réponse de Jarvis",
    /** How the answer opens whole in a large panel, read by a screen reader. */
    open: "Entrée pour l'ouvrir en grand",
    /** The request's scrolling region, read by a screen reader. */
    request: "Ta demande",
    /** The receipts under the answer, read by a screen reader. */
    receipts: "Actions de Jarvis",
    /** The receipts the answer's box has no room for (two at least), `alone` when it shows none. */
    otherReceipts: (others: number, notDone: number, alone: boolean) => {
      const actions = alone ? `${others} actions` : `et ${others} autres actions`;
      return notDone === 0 ? actions : `${actions}, dont ${notDone} en échec ou ${notDone === 1 ? "refusée" : "refusées"}`;
    },
    /** A turn stopped before its end (`turn.ended` interrupted). */
    interrupted: "Réponse arrêtée.",
    /** A turn that failed without saying why. */
    failed: "La réponse a échoué.",
    /** Shown on the settings or history while Jarvis answers. */
    answering: "Jarvis répond",
    /** Shown on the settings or history once Jarvis finished answering. */
    answered: "Jarvis a répondu",
    /** Opens the full screen to read the answer. */
    show: "Voir la réponse",
  },
  /** The recent exchanges shown on the right of the full screen (JAR-571). */
  exchanges: {
    /** The region's name and the focusable handle that recalls the list. */
    title: "Derniers échanges",
    /** Opens the full history screen from the recent exchanges zone. */
    allHistory: "Tout l'historique",
  },
  /** The microphone's buttons, by the keyboard entry. */
  microphone: {
    cut: "Couper le micro",
    open: "Rétablir le micro",
    /** Click to speak, in hands-free mode. */
    talk: "Parler",
    /** Held to speak, in push to talk. */
    hold: "Maintenir pour parler",
    /** Shown when a click arrives without a held press, as from an accessibility tool. */
    holdHint: "Pour parler, maintiens Espace, Entrée ou le bouton de la souris enfoncé.",
    /** Why the talk button is disabled. */
    muted: "Micro coupé",
    noDevice: "Aucun micro",
    unavailable: "Voix indisponible",
    starting: "La voix démarre",
    refused: "Le micro n'a pas changé. Réessaie dans un instant.",
    unreachable: "Jarvis ne répond pas : le micro n'a pas changé.",
    /** Shown when `listen.wake` is refused or never reached the core. */
    wakeRefused: "L'écoute n'a pas démarré. Réessaie dans un instant.",
    wakeUnreachable: "Jarvis ne répond pas : l'écoute n'a pas démarré.",
  },
  /** The files attached to a request. */
  files: {
    attached: "Fichiers joints",
    remove: (name: string) => `Retirer ${name}`,
  },
  entry: {
    /** The button that opens the field. */
    open: "Écrire",
    /** « + », read by a screen reader and shown under the pointer. */
    attach: "Joindre des fichiers",
    paste: "Coller",
    pasteFailed: "Jarvis n'a pas pu coller. Essaie Ctrl + V.",
    pasteNothing: "Rien à coller : copie un texte ou une image.",
    pasteFile: "Seuls un texte ou une image PNG ou JPEG se collent. Joins ce fichier avec +.",
    saveFailed: "Jarvis n'a pas pu enregistrer l'image. Colle-la encore et choisis un autre dossier.",
    pickFailed: "Jarvis n'a pas pu ouvrir le choix des fichiers.",
    /** The field's name, read by a screen reader. */
    label: "Écrire à Jarvis",
    placeholder: "Écris ta demande, Entrée pour l'envoyer",
    send: "Envoyer",
    /** Sends `conversation.suspend` while an answer runs or is spoken. */
    stop: "Arrêter",
    /** The same command while Jarvis only listens. */
    pause: PAUSE_LISTENING,
    /** The core could not be reached. */
    unreachable: "Jarvis ne répond pas : la demande n'est pas partie.",
    modelUnavailable: "Le modèle n'est pas prêt : réessaie dans un instant.",
    updateInstalling: "Jarvis se met à jour : réessaie dans un instant.",
    /** Another refusal of `turn.submit` or `turn.interrupt`. */
    refused: "Jarvis n'a pas pu prendre la demande.",
  },
  /** Requests offered on the full screen at rest (JAR-544). */
  suggestions: {
    /** Names the row of suggestions for a screen reader. */
    label: "Suggestions de demandes",
    /** Connected accounts, named by the tool their server lists. */
    accounts: {
      list_events: { en: "What's on my calendar?", fr: "Qu'est-ce que j'ai de prévu ?" },
      search_threads: { en: "Search my e-mails", fr: "Cherche dans mes e-mails" },
    },
  },
  /**
   * Jarvis's own voice, by the keyboard entry and in the orb's menu: « le
   * son », told apart from « Arrêter la voix », which stops one answer.
   */
  voiceOutput: {
    cut: "Couper le son",
    restore: "Rétablir le son",
    refused: "La voix n'a pas changé. Réessaie dans un instant.",
    unreachable: "Jarvis ne répond pas : la voix n'a pas changé.",
  },
  popups: {
    /** The frame's close button, read by a screen reader (the glyph is ×). */
    close: "Fermer",
    /** The privacy line, by the note the plugin picked. */
    privacy: PRIVACY,
    /** Shown on a popup whose command the core refused. */
    refused: "Jarvis n'a pas pu le faire. Réessaie dans un instant.",
    /** Shown on a popup whose command never reached the core. */
    unreachable: UNREACHABLE,
    web: {
      sources: "Sources",
      /** Under « Sources »: what was sent to the search service. */
      query: (query: string) => `Recherche : ${query}`,
      /** A citation's name for a screen reader: « Source 1 : Brave Search API… ». */
      cite: (number: number, title: string) => `Source ${number} : ${title}`,
      /** A source whose address is not a web page: shown, not linked. */
      noLink: "adresse non ouvrable",
      /** The answer cites a source the list does not have. */
      unknownCite: (number: number) => `Source ${number} introuvable`,
      /** What leaves the computer for a web search: the query only. */
      privacy: PRIVACY.only_query_sent,
    },
    /** « Regarder l'écran » (`PopupEcran`). */
    screen: {
      /** The card's heading before the plugin sends the question. */
      title: "Regard sur l'écran",
      modes: {
        zone: "Zone",
        window: "Fenêtre",
        screen: "Écran entier",
      } satisfies Record<LookMode, string>,
      /** The card while the plugin has not sent its answer. */
      lookingArea: "Jarvis regarde la zone choisie.",
    },
    /** « Fichier modifié » (`PopupFichier`). */
    file: {
      title: (file: string) => `Jarvis a modifié ${file}`,
      /** Where and when: « Dans ~/projets/api, il y a quelques secondes ». */
      subtitle: (folder: string, since: string) => `Dans ${folder}, ${since}`,
      since: {
        seconds: "il y a quelques secondes",
        minute: "il y a une minute",
        minutes: (n: number) => `il y a ${n} minutes`,
        hour: "il y a une heure",
        hours: (n: number) => `il y a ${n} heures`,
      },
      /** The diff, read by a screen reader. */
      diff: "Lignes modifiées",
      /** Each line's kind, read by a screen reader (the colors and the sign show it). */
      kinds: {
        kept: "inchangée",
        removed: "retirée",
        added: "ajoutée",
      } satisfies Record<DiffLine["kind"], string>,
      line: (n: number) => `ligne ${n}`,
      undo: "Annuler la modification",
      undone: "Modification annulée.",
      open: "Ouvrir le fichier",
    },
    /** The Office surfaces. */
    office: {
      changes: (count: number, document: string) =>
        `${count} modification${count > 1 ? "s" : ""} dans ${document}`,
      tracked: "En suivi des modifications.",
      list: "Modifications",
      acceptAll: "Accepter tout",
      showIn: (app: string) => `Voir dans ${app}`,
      /** A button whose surface does not name its application. */
      open: "Ouvrir dans Office",
      cancel: "Annuler",
      slideAdded: (slide: number, document: string) => `Diapositive ${slide} ajoutée à ${document}`,
    },
  },
} as const;
