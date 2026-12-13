// The Office demo's data, taken from the mockup `PopupOffice.dc.html`:
// what jarvis.office sends through the core's popup surfaces. Dev only.

import type { OfficeChanges, SlideRendered } from "../popups/office/changes";

/** The mockup's changes in Rapport T4.docx. */
export const officeChanges: OfficeChanges = {
  app: "word",
  document: "Rapport T4.docx",
  changes: [
    "Synthèse : « en légère hausse » devient « progresse de 6 % par rapport au T3 »",
    "Ajout du nombre de commandes en retard, tiré de Suivi commandes.xlsx",
    "Nouvelle action : suivi hebdomadaire des retards",
  ],
};

/**
 * The Office demo's timeline: the changes' card opens at 0.3 s, the render's
 * at 2.8 s, after the last change (the mockup's delays).
 */
export const OFFICE_TIMELINE = Object.freeze({ openAtMs: 300, slideAfterMs: 2500 });

// The slide the mockup draws: a title bar, three lines of text, four bars.
const slideSvg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 225">
<rect width="400" height="225" fill="#fff"/>
<rect x="20" y="16" width="216" height="12" fill="#2b4a6f"/>
<rect x="20" y="50" width="164" height="6" fill="#c5ced8"/>
<rect x="20" y="63" width="136" height="6" fill="#c5ced8"/>
<rect x="20" y="76" width="148" height="6" fill="#c5ced8"/>
<rect x="210" y="128" width="38" height="81" fill="#9fb4cc"/>
<rect x="254" y="101" width="38" height="108" fill="#9fb4cc"/>
<rect x="298" y="115" width="38" height="94" fill="#9fb4cc"/>
<rect x="342" y="79" width="38" height="130" fill="#2b4a6f"/>
</svg>`;

/** The mockup's added slide, its render drawn as the mockup draws it. */
export const slideRendered: SlideRendered = {
  document: "Revue T4.pptx",
  slide: 4,
  image: `data:image/svg+xml,${encodeURIComponent(slideSvg)}`,
  alt: "Diapositive avec un titre, trois lignes de texte et un graphique en quatre barres.",
  verdict: "Mise en page « Titre et contenu » du modèle, aucun texte qui déborde.",
};
