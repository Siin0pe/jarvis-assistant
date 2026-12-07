// The e-mail template and Office demos' data (JAR-163), taken from the
// mockups `PopupEmail.dc.html` and `PopupOffice.dc.html`: what jarvis.mail
// (JAR-30) and jarvis.office (JAR-26, JAR-27) will send once the core's
// popup surfaces exist (JAR-169). Dev only.

import type { FieldValues, MailTemplate } from "../popups/mail/template";
import type { OfficeChanges, SlideRendered } from "../popups/office/changes";

const text = (value: string) => ({ kind: "text", text: value }) as const;
const field = (id: string) => ({ kind: "field", field: id }) as const;

/** The mockup's four templates; the first one is the mockup's message. */
export const mailTemplates: MailTemplate[] = [
  {
    id: "delay",
    name: "Retard de livraison",
    to: "j.durand@exemple.fr",
    subject: [text("Commande "), field("order"), text(" : nouvelle date de livraison")],
    body: [
      [text("Bonjour Monsieur Durand,")],
      [
        text("Votre commande "),
        field("order"),
        text(" prend du retard. La livraison est désormais prévue le "),
        field("date"),
        text("."),
      ],
      [text("Nous sommes désolés pour ce contretemps. Si cette date ne vous convient pas, répondez simplement à ce message.")],
      [text("Bien cordialement,\nCamille")],
    ],
    fields: [
      { id: "order", label: "Numéro de commande", hole: "n° à compléter", example: "Par exemple 4821" },
      { id: "date", label: "Nouvelle date", hole: "date à compléter", example: "Par exemple 12 décembre" },
    ],
  },
  {
    id: "invoice",
    name: "Relance de facture",
    to: "compta@exemple.fr",
    subject: [text("Facture "), field("invoice"), text(" en attente de règlement")],
    body: [
      [text("Bonjour,")],
      [
        text("Sauf erreur de notre part, la facture "),
        field("invoice"),
        text(" n'a pas encore été réglée. Pourriez-vous nous dire quand le paiement est prévu ?"),
      ],
      [text("Bien cordialement,\nCamille")],
    ],
    fields: [{ id: "invoice", label: "Numéro de facture", hole: "n° à compléter", example: "Par exemple F-2026-118" }],
  },
  {
    id: "thanks",
    name: "Merci pour le rendez-vous",
    to: "m.leroy@exemple.fr",
    subject: [text("Merci pour notre rendez-vous")],
    body: [
      [text("Bonjour Madame Leroy,")],
      [text("Merci pour le temps que vous nous avez accordé. Je vous envoie le compte rendu dans la semaine.")],
      [text("Bien cordialement,\nCamille")],
    ],
    fields: [],
  },
  {
    id: "away",
    name: "Absence",
    to: "equipe@exemple.fr",
    subject: [text("Absente jusqu'au "), field("back")],
    body: [
      [text("Bonjour à tous,")],
      [text("Je serai absente jusqu'au "), field("back"), text(". Pour toute urgence, écrivez à "), field("backup"), text(".")],
      [text("Camille")],
    ],
    fields: [
      { id: "back", label: "Date de retour", hole: "date à compléter", example: "Par exemple 5 janvier" },
      { id: "backup", label: "Qui me remplace", hole: "contact à compléter", example: "Par exemple Hugo" },
    ],
  },
];

/** The e-mail demo's timeline (ms on the demo clock): opens, then types both fields. */
export const MAIL_TIMELINE = Object.freeze({
  openAtMs: 300,
  typing: [
    { field: "order", value: "4821", fromMs: 1400, everyMs: 140 },
    { field: "date", value: "12 décembre", fromMs: 2300, everyMs: 80 },
  ],
});

/** When the typing ends: the demo rests after it. */
export const MAIL_TYPED_AT_MS = Math.max(
  ...MAIL_TIMELINE.typing.map((step) => step.fromMs + step.everyMs * (step.value.length - 1)),
);

/** What the demo has typed at `nowMs`, a character every `everyMs` from `fromMs`. */
export function typedAt(nowMs: number): FieldValues {
  const values: Record<string, string> = {};
  for (const step of MAIL_TIMELINE.typing) {
    if (nowMs < step.fromMs) continue;
    const count = Math.min(step.value.length, Math.floor((nowMs - step.fromMs) / step.everyMs) + 1);
    values[step.field] = step.value.slice(0, count);
  }
  return values;
}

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
