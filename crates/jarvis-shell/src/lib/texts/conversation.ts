// What a conversation shows: the approval card, the answer, the keyboard
// entry, and the popups a plugin shows. Part of `texts` (JAR-284).

import type { DiffLine } from "../protocol/DiffLine";
import type { LookMode } from "../protocol/LookMode";
import { PRIVACY } from "./privacy";

/** Small counts said in words (« Il manque deux informations »), from 0. */
const numberWords = ["zéro", "une", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix"];

/** « un » to « dix », as the mockups write a count; digits past ten. */
function frenchNumber(count: number): string {
  const words = ["", "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix"];
  return words[count] || String(count);
}

export const conversation = {
  approval: {
    /** The card's kicker (mockup 02). */
    waiting: "Jarvis attend ta réponse",
    run: "Lancer",
    no: "Non",
    /** « Toujours », for the precise value shown (ADR-0010). */
    alwaysValue: "Toujours pour cette valeur",
    /** « Toujours », for a tool asked only by the validation mode. */
    alwaysTool: "Toujours pour cet outil",
    /** Before the folder a call acts in. */
    folder: "Dans",
    /** ADR-0030's warning; the sources follow. */
    untrusted: (sources: string) =>
      `Attention : cette étape suit la lecture de ${sources}. Vérifie que c'est bien toi qui la demandes.`,
    voiceBoth: "Tu peux aussi répondre « oui » ou « non » à voix haute.",
    voiceNo: "Tu peux aussi répondre « non » à voix haute ; « oui » se donne ici.",
    keysRun: "Entrée pour lancer, Échap pour refuser",
    keysNo: "Échap pour refuser",
    /** Shown when the core did not take the answer; its reason follows. */
    refused: "La réponse n'a pas été prise :",
    /** Shown when the answer could not reach the core. */
    unsent: "La réponse n'a pas pu être envoyée.",
  },
  answer: {
    /** The answer's scrolling region, read by a screen reader. */
    region: "Réponse de Jarvis",
    /** The request's scrolling region, read by a screen reader. */
    request: "Ta demande",
    /** A turn stopped before its end (`turn.ended` interrupted). */
    interrupted: "Réponse arrêtée.",
    /** A turn that failed without saying why. */
    failed: "La réponse a échoué.",
  },
  entry: {
    /** The button that opens the field. */
    open: "Écrire",
    /** The field's name, read by a screen reader. */
    label: "Écrire à Jarvis",
    placeholder: "Écris ta demande, Entrée pour l'envoyer",
    send: "Envoyer",
    /** Sends `turn.interrupt` for the running turn. */
    stop: "Arrêter",
    /** The core could not be reached. */
    unreachable: "Jarvis ne répond pas : la demande n'est pas partie.",
    modelUnavailable: "Le modèle n'est pas prêt : réessaie dans un instant.",
    /** Another refusal of `turn.submit` or `turn.interrupt`. */
    refused: "Jarvis n'a pas pu prendre la demande.",
  },
  popups: {
    /** The frame's close button, read by a screen reader (the glyph is ×). */
    close: "Fermer",
    /** The privacy line, by the note the plugin picked. */
    privacy: PRIVACY,
    /** Shown on a popup whose command the core refused, with its code. */
    refused: (code: string) => `Jarvis n'a pas pu le faire (${code}).`,
    web: {
      /** The heading: « Jarvis a trouvé quatre sources ». */
      found: (count: number) =>
        count === 0
          ? "Jarvis n'a trouvé aucune source"
          : `Jarvis a trouvé ${count === 1 ? "une source" : `${frenchNumber(count)} sources`}`,
      sources: "Sources",
      /** Under « Sources »: what was sent to the search service. */
      query: (query: string) => `Recherche : ${query}`,
      /** In place of the site, for a page the answer does not rest on. */
      notOpened: "Trouvé, pas ouvert",
      /** A citation's name for a screen reader: « Source 1 : Brave Search API… ». */
      cite: (number: number, title: string) => `Source ${number} : ${title}`,
      /** A source whose address is not a web page: shown, not linked. */
      noLink: "adresse non ouvrable",
      /** The answer cites a source the list does not have. */
      unknownCite: (number: number) => `Source ${number} introuvable`,
      /** JAR-169's `only_query_sent`. */
      privacy: PRIVACY.only_query_sent,
    },
    /** « Regarder l'écran » (`PopupEcran`, JAR-162). */
    screen: {
      /** The card's heading before the plugin sends the question. */
      title: "Regard sur l'écran",
      /** The toolbar, read by a screen reader. */
      toolbar: "Zone à regarder",
      modes: {
        zone: "Zone",
        window: "Fenêtre",
        screen: "Écran entier",
      } satisfies Record<LookMode, string>,
      look: "Regarder",
      /** The look button while Jarvis looks. */
      looking: "Jarvis regarde…",
      /** The selection, read by a screen reader while Jarvis looks. */
      lookingArea: "Jarvis regarde la zone choisie.",
      privacy: PRIVACY.analyzed_locally_not_saved,
      save: "Enregistrer l'image",
      lookElsewhere: "Regarder ailleurs",
    },
    /** « Fichier modifié » (`PopupFichier`, JAR-162). */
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
      undoing: "Annulation…",
      undone: (file: string) => `Modification annulée : ${file} a retrouvé sa version d'avant.`,
      open: "Ouvrir le fichier",
      privacy: PRIVACY.kept_undoable,
    },
    /** The e-mail template surface (JAR-163). */
    mail: {
      title: "Modèles d'e-mails",
      list: "Modèles",
      newTemplate: "Nouveau modèle",
      preview: "Aperçu",
      to: "À",
      subject: "Objet",
      /** The right column's heading: how much the template still lacks. */
      missing: (count: number) =>
        count === 0
          ? "Tout est complété"
          : count === 1
            ? "Il manque une information"
            : `Il manque ${count < numberWords.length ? numberWords[count] : count} informations`,
      dictate: "Tu peux aussi les dicter.",
      nothingSent: "Jarvis n'envoie rien : le message s'ouvre dans ta messagerie.",
      open: "Ouvrir dans la messagerie",
      copy: "Copier le texte",
      copied: "Texte copié.",
      copyFailed: "Le texte n'a pas pu être copié.",
      /** Said under the buttons when the core cannot open the mail application yet. */
      openUnavailable: "L'ouverture dans la messagerie n'est pas encore reliée.",
    },
    /** The Office surfaces (JAR-163). */
    office: {
      eyebrow: "Documents Office",
      changes: (count: number, document: string) =>
        `${count} modification${count > 1 ? "s" : ""} dans ${document}`,
      tracked: "En suivi des modifications. Mise en forme d'origine conservée.",
      list: "Modifications",
      acceptAll: "Accepter tout",
      showIn: (app: string) => `Voir dans ${app}`,
      /** A button whose surface does not name its application. */
      open: "Ouvrir dans Office",
      cancel: "Annuler",
      /** Said under the buttons when the core cannot act on the document yet. */
      actionsUnavailable: "Ces actions ne sont pas encore reliées au document.",
      rendered: "Vérifié par rendu",
      slideAdded: (slide: number, document: string) => `Diapositive ${slide} ajoutée à ${document}`,
    },
  },
} as const;
