// The popup frame's demo (JAR-160): one page per surface the next tickets
// build, `?demo=popup_<surface>`, each with the mockup's heading and privacy
// line. Their content comes with JAR-161 to JAR-163, and their data with the
// core's popup surfaces (JAR-7's proposal). Dev only.

import type { PopupPlacement } from "../popups/PopupFrame.svelte";
import type { WebAnswer } from "../popups/web/sources";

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
  // PopupWeb: answer and sources. Drawn by `WebSearchPopup` from
  // `webSample` below (JAR-161); this entry names its page.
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

/** `PopupWeb`'s search, its answer and its four sources (JAR-161). */
export const webSample: WebAnswer = {
  question: "Quels serveurs MCP de recherche web gratuits peut-on brancher ?",
  query: "serveur MCP recherche web gratuit",
  answer: [
    [
      { text: "Deux options tiennent la route sans frais. L'API de Brave a une offre gratuite avec un quota mensuel" },
      { cite: 1 },
      { text: ". SearXNG s'héberge soi-même et ne dépend d'aucun compte" },
      { cite: 2 },
      { text: "." },
    ],
    [{ text: "Les deux existent déjà comme serveurs MCP dans la liste de référence" }, { cite: 3 }, { text: "." }],
  ],
  sources: [
    { title: "Brave Search API, offres et quotas", domain: "brave.com", url: "https://brave.com/search/api/", opened: true },
    { title: "SearXNG, installation", domain: "docs.searxng.org", url: "https://docs.searxng.org/admin/installation.html", opened: true },
    {
      title: "Serveurs MCP de référence",
      domain: "github.com",
      url: "https://github.com/modelcontextprotocol/servers",
      opened: true,
    },
    { title: "Comparatif de moteurs pour agents", domain: "example.org", url: "https://example.org/comparatif", opened: false },
  ],
};

/**
 * The web search demo's timeline, longer than the others: once its sources
 * are in (2.5 s), each citation is pointed at in turn, then none, then the
 * popup closes; the bench's GIF steps it (6 s at most).
 */
export const WEB_TIMELINE = Object.freeze({
  openAtMs: 300,
  points: Object.freeze([
    { atMs: 2800, cite: 1 },
    { atMs: 3500, cite: 2 },
    { atMs: 4200, cite: 3 },
    { atMs: 4900, cite: null },
  ]),
  closeAtMs: 5400,
});

/** The citation the web demo points at, at `nowMs` of its timeline. */
export function pointedAt(nowMs: number): number | null {
  let cite: number | null = null;
  for (const point of WEB_TIMELINE.points) if (nowMs >= point.atMs) cite = point.cite;
  return cite;
}
