// Every text the HUD shows, in one module: French for now, as the mockups;
// English comes later by swapping this module (HUD rules, § 2).

/** The states a status badge names. */
export type BadgeState = "active" | "ready" | "waiting" | "working";

export const texts = {
  badge: {
    active: "Actif",
    ready: "Prêt",
    waiting: "En attente",
    working: "En cours",
  } satisfies Record<BadgeState, string>,
  progress: {
    /** Read by a screen reader when the progress has no known end. */
    indeterminate: "En cours",
  },
} as const;

/** The first journey: write, read the answer, interrupt, answer the card (JAR-141). */
export const journeyTexts = {
  title: "Parler à Jarvis",
  field: "Ta demande",
  placeholder: "Écris ta demande, puis Entrée",
  send: "Envoyer",
  sending: "Envoi…",
  interrupt: "Interrompre",
  answer: "Réponse",
  noAnswer: "Pas encore de demande.",
  thinking: "Jarvis réfléchit…",
  interrupted: "Réponse interrompue.",
  failed: "La réponse a échoué :",
  card: "Je continue ?",
  cardHint: "Réponds avec les boutons, ou écris « oui » ou « non ».",
  cardHintOnScreen: "Confirme avec les boutons : « oui » écrit ou dit n'est pas pris pour cette étape.",
  untrusted: "Cette étape suit un contenu venu de l'extérieur :",
  yes: "Oui",
  no: "Non",
  allowed: "Tu as dit oui.",
  denied: "Tu as dit non.",
  modelStarting: "Le modèle démarre : ta demande pourra partir dans un instant.",
  modelDown: "Le modèle est arrêté : aucune demande ne peut partir.",
  unreachable: "La commande n'a pas atteint le cœur :",
} as const;

/** Why the core refused a request, in the user's words. */
export const refusalTexts = {
  model_unavailable: "Le modèle n'est pas encore prêt. Réessaie dans un instant.",
  unknown_turn: "Ce tour n'existe plus.",
  unknown_plan: "Cette carte n'est plus ouverte.",
  invalid: "Pas pris :",
  other: "Le cœur a refusé la commande :",
} as const;
