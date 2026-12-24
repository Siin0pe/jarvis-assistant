// The bridge's first journey: write, read the answer, interrupt,
// answer the card, and why the core refused a request. Part of `texts`.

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
  cardHintOnScreen: "Confirme avec les boutons : ici, « oui » écrit ou dit ne compte pas.",
  untrusted: "Cette étape suit un contenu venu de l'extérieur :",
  yes: "Oui",
  no: "Non",
  allowed: "Tu as dit oui.",
  denied: "Tu as dit non.",
  modelStarting: "Le modèle démarre : réessaie dans un instant.",
  modelDown: "Le modèle est arrêté : aucune demande ne peut partir.",
  unreachable: "La commande n'a pas atteint le cœur :",
} as const;

/** Why the core refused a request, in the user's words. */

export const refusalTexts = {
  model_unavailable: "Le modèle n'est pas encore prêt. Réessaie dans un instant.",
  update_installing: "Jarvis se met à jour. Réessaie dans un instant.",
  unknown_turn: "Ce tour n'existe plus.",
  unknown_plan: "Cette carte n'est plus ouverte.",
  invalid: "Pas pris :",
  other: "Le cœur a refusé la commande :",
} as const;

/** What the central core says in each of its states. */
