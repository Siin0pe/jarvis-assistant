// The popup frame's demo (JAR-160): one page per surface the next tickets
// build, `?demo=popup_<surface>`, each with the mockup's heading and privacy
// line. Their content comes with JAR-161 to JAR-163, and their data with the
// core's popup surfaces (JAR-7's proposal). Dev only.

import type { PopupPlacement } from "../popups/PopupFrame.svelte";

/** What the frame shows for one surface, taken from its mockup. */
export interface PopupSample {
  placement: PopupPlacement;
  width?: number;
  title: string;
  subtitle?: string;
  privacy?: string;
  /** The ticket that builds the surface's content. */
  ticket: string;
}

/** The surfaces of `Popup*.dc.html`, by `?demo=popup_<name>`. */
export const popupSamples = {
  // PopupWeb: answer and sources.
  web: {
    placement: "center",
    title: "Jarvis a trouvé quatre sources",
    subtitle: "Recherche : serveur MCP recherche web gratuit",
    privacy:
      "Seule la recherche est sortie de cet ordinateur, vers le service de recherche. La réponse a été écrite en local.",
    ticket: "JAR-161",
  },
  // PopupEcran: the answer card about the area looked at.
  screen: {
    placement: "orb",
    width: 440,
    title: "Qu'est-ce qui cloche sur ce graphique ?",
    privacy: "Image analysée sur cet ordinateur, non enregistrée.",
    ticket: "JAR-162",
  },
  // PopupFichier: the change and its undo.
  file: {
    placement: "orb",
    width: 520,
    title: "Jarvis a modifié jest.config.js",
    subtitle: "Dans ~/projets/api, il y a quelques secondes",
    privacy: "Chaque modification reste annulable un moment, et une copie de l'ancienne version est gardée.",
    ticket: "JAR-162",
  },
  // PopupEmail: the template to complete.
  email: {
    placement: "center",
    title: "Modèle d'e-mail : Retard de livraison",
    privacy: "Jarvis n'envoie rien : le message s'ouvre dans ta messagerie.",
    ticket: "JAR-163",
  },
  // PopupOffice: the tracked changes, beside Word; the mockup has no
  // privacy line, and the frame shows none.
  office: {
    placement: "side",
    width: 448,
    title: "3 modifications dans Rapport T4.docx",
    subtitle: "En suivi des modifications. Mise en forme d'origine conservée.",
    ticket: "JAR-163",
  },
} satisfies Record<string, PopupSample>;

/** A surface of the demo. */
export type PopupSurface = keyof typeof popupSamples;

/** The demo's timeline, in ms on the demo clock: opens, then closes. */
export const POPUP_TIMELINE = Object.freeze({ openAtMs: 300, closeAtMs: 3000 });
