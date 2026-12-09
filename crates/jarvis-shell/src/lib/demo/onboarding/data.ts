// The onboarding mockups (JAR-255), demo only: the seven steps of the first
// launch as the ticket describes them, and the four error cases. Every model
// name, size and speed here is a placeholder marked « exemple »: none is a
// real catalogue entry, none is measured. `data.test.ts` checks that rule.
//
// The pages take `&step=<key>&theme=<dark|light>`; the capture bench sets
// both, so a still image is always one named step in one named theme.

/** The two themes the mockups exist in. */
export type ThemeName = "dark" | "light";

/** The themes in the order the bench captures them. */
export const THEMES: readonly ThemeName[] = ["dark", "light"];

/** One step of the first launch, or one error case. */
export interface MockupStep {
  /** Name in the address and in the step rail. */
  key: StepKey;
  /** The word on its rail entry. */
  label: string;
  /** The screen's heading. */
  title: string;
  /** The sentence under the heading. */
  lead: string;
}

/** The seven steps, and the four error cases beside them. */
export type StepKey =
  | "bienvenue"
  | "machine"
  | "modele"
  | "langue_voix"
  | "micro"
  | "telechargement"
  | "pret"
  | "erreur_gpu"
  | "erreur_vram"
  | "erreur_micro"
  | "erreur_telechargement";

/** An error case, named so `stepNumber` can place it. */
export type ErrorKey = Extract<StepKey, `erreur_${string}`>;

/** The seven steps of the ticket, in its order. */
export const STEPS: readonly MockupStep[] = [
  {
    key: "bienvenue",
    label: "Bienvenue",
    title: "Bienvenue dans Jarvis",
    lead: "Un assistant qui vit sur cet ordinateur. Quelques étapes pour l'installer, et il est à toi.",
  },
  {
    key: "machine",
    label: "La machine",
    title: "Ce que Jarvis a trouvé",
    lead: "Jarvis lit la carte graphique et sa mémoire vidéo pour choisir un modèle qui tient. Rien n'est envoyé.",
  },
  {
    key: "modele",
    label: "Le modèle",
    title: "Choisis ton modèle de langage",
    lead: "Celui qui correspond à ta machine est déjà choisi. Tu peux en prendre un autre, ou apporter le tien.",
  },
  {
    key: "langue_voix",
    label: "Langue et voix",
    title: "Dans quelle langue veux-tu lui parler ?",
    lead: "La voix et les réponses suivent ce choix. Tu pourras le changer dans les réglages.",
  },
  {
    key: "micro",
    label: "Micro et mot-clé",
    title: "Apprends-lui à t'entendre",
    lead: "Choisis le micro, vérifie le niveau, puis dis « Jarvis » une fois pour vérifier que le réveil marche.",
  },
  {
    key: "telechargement",
    label: "Téléchargement",
    title: "Jarvis télécharge ses modèles",
    lead: "Tout se passe sur cet ordinateur. Tu peux fermer Jarvis : le téléchargement continue et reprendra plus tard.",
  },
  {
    key: "pret",
    label: "Prêt",
    title: "Tout est prêt",
    lead: "Un raccourci pour lui parler, et une première question pour essayer.",
  },
];

/** The four error cases: each belongs to one step of the rail. */
export const ERRORS: readonly MockupStep[] = [
  {
    key: "erreur_gpu",
    label: "Pas de carte graphique",
    title: "Aucune carte graphique reconnue",
    lead: "Jarvis a cherché une carte graphique et n'en a trouvé aucune. Il peut quand même fonctionner, sur le processeur.",
  },
  {
    key: "erreur_vram",
    label: "Mémoire vidéo insuffisante",
    title: "Mémoire vidéo insuffisante",
    lead: "La carte graphique trouvée a moins de mémoire que le plus petit modèle ne demande. Il reste deux issues.",
  },
  {
    key: "erreur_micro",
    label: "Pas de micro",
    title: "Aucun micro trouvé",
    lead: "Jarvis n'a vu aucun micro sur cet ordinateur. Deux issues s'offrent à toi.",
  },
  {
    key: "erreur_telechargement",
    label: "Téléchargement en échec",
    title: "Le téléchargement s'est arrêté",
    lead: "Un fichier n'est pas arrivé au bout. Rien n'est perdu : tu peux réessayer, ou reprendre plus tard.",
  },
];

/** Every page of the mockup, in the rail's order and then the error cases. */
const ALL_STEPS: readonly MockupStep[] = [...STEPS, ...ERRORS];

/** The rail entry each step or error lights. */
const RAIL: Record<StepKey, number> = {
  bienvenue: 1,
  machine: 2,
  modele: 3,
  langue_voix: 4,
  micro: 5,
  telechargement: 6,
  pret: 7,
  erreur_gpu: 2,
  erreur_vram: 2,
  erreur_micro: 5,
  erreur_telechargement: 6,
};

/** Where each step goes forward, and back; `null` at an end. */
const NEXT: Record<StepKey, StepKey | null> = {
  bienvenue: "machine",
  machine: "modele",
  modele: "langue_voix",
  langue_voix: "micro",
  micro: "telechargement",
  telechargement: "pret",
  pret: null,
  erreur_gpu: "modele",
  erreur_vram: "modele",
  erreur_micro: "telechargement",
  erreur_telechargement: "telechargement",
};

const PREVIOUS: Record<StepKey, StepKey | null> = {
  bienvenue: null,
  machine: "bienvenue",
  modele: "machine",
  langue_voix: "modele",
  micro: "langue_voix",
  telechargement: "micro",
  pret: "telechargement",
  erreur_gpu: "machine",
  erreur_vram: "machine",
  erreur_micro: "micro",
  erreur_telechargement: "telechargement",
};

/** The word on the button that leaves each step. */
const NEXT_LABEL: Record<StepKey, string> = {
  bienvenue: "Commencer",
  machine: "Choisir le modèle",
  modele: "Garder ce modèle",
  langue_voix: "Continuer",
  micro: "Continuer",
  telechargement: "Continuer en arrière-plan",
  pret: "Revenir au début",
  erreur_gpu: "Continuer sur le processeur",
  erreur_vram: "Choisir un modèle plus léger",
  erreur_micro: "Continuer sans micro",
  erreur_telechargement: "Réessayer",
};

/** The word on the button that goes back from each step. */
const PREVIOUS_LABEL: Record<StepKey, string> = {
  bienvenue: "Précédent",
  machine: "Précédent",
  modele: "Précédent",
  langue_voix: "Précédent",
  micro: "Précédent",
  telechargement: "Précédent",
  pret: "Précédent",
  erreur_gpu: "Revenir à la détection",
  erreur_vram: "Revenir à la détection",
  erreur_micro: "Revenir au micro",
  erreur_telechargement: "Revenir au téléchargement",
};

/** What Jarvis found on the machine, all of it an example. */
export const MACHINE = Object.freeze({
  card: "Carte graphique (exemple)",
  memory: "8 Go (exemple)",
  minimum: "4 Go (exemple)",
  foundForError: "3 Go (exemple)",
});

/** One model of the example catalogue. */
export interface ModelChoice {
  key: string;
  /** « Modèle 8 Go (exemple) ». */
  title: string;
  /** Its size on disk, marked as an example. */
  size: string;
  /** Its estimated speed, marked as an example. */
  speed: string;
  /** What it can do, in a few words. */
  abilities: string;
  /** Whether it fits the example's 8 Go of video memory. */
  fits: boolean;
  /** The one preselected for that memory. */
  recommended: boolean;
}

/**
 * The example catalogue: the sizes the ticket names, no real model among
 * them. The 4 and 8 Go models fit the example machine, the others call for
 * a bigger card.
 */
export const MODELS: readonly ModelChoice[] = [
  {
    key: "4",
    title: "Modèle 4 Go (exemple)",
    size: "2,4 Go (exemple)",
    speed: "≈ 10 tk/s (exemple)",
    abilities: "conversation courte, résumé de textes",
    fits: true,
    recommended: false,
  },
  {
    key: "8",
    title: "Modèle 8 Go (exemple)",
    size: "5,1 Go (exemple)",
    speed: "≈ 18 tk/s (exemple)",
    abilities: "réponses détaillées, documents, images",
    fits: true,
    recommended: true,
  },
  {
    key: "12",
    title: "Modèle 12 Go (exemple)",
    size: "7,8 Go (exemple)",
    speed: "≈ 14 tk/s (exemple)",
    abilities: "longs documents, réponses plus fines",
    fits: false,
    recommended: false,
  },
  {
    key: "16",
    title: "Modèle 16 Go (exemple)",
    size: "10,2 Go (exemple)",
    speed: "≈ 11 tk/s (exemple)",
    abilities: "analyse de plusieurs documents",
    fits: false,
    recommended: false,
  },
  {
    key: "32",
    title: "Modèle 32 Go (exemple)",
    size: "19,6 Go (exemple)",
    speed: "≈ 8 tk/s (exemple)",
    abilities: "documents entiers, raisonnement long",
    fits: false,
    recommended: false,
  },
];

/** The microphones the example machine lists. */
export const MICROPHONES: readonly string[] = [
  "Micro du système (exemple)",
  "Micro USB (exemple)",
  "Micro du casque (exemple)",
];

/** One row of the download. */
export interface DownloadItem {
  key: string;
  label: string;
  state: "ready" | "working" | "waiting" | "error";
  note: string;
}

/** The parts downloading in the example, one ready, one under way, two waiting. */
export const DOWNLOAD_ITEMS: readonly DownloadItem[] = [
  { key: "language", label: "Modèle de langage (exemple)", state: "ready", note: "Téléchargé" },
  { key: "vision", label: "Vision (exemple)", state: "working", note: "42 %" },
  { key: "listening", label: "Écoute (exemple)", state: "waiting", note: "En attente" },
  { key: "voice", label: "Voix française (exemple)", state: "waiting", note: "En attente" },
];

/** The language model when the connection dropped. */
export const DOWNLOAD_FAILED: DownloadItem = {
  key: "language",
  label: "Modèle de langage (exemple)",
  state: "error",
  note: "Connexion interrompue (exemple)",
};

/** The whole download, as the failure shows it. */
export const FAILED_DOWNLOAD: readonly DownloadItem[] = [
  DOWNLOAD_FAILED,
  ...DOWNLOAD_ITEMS.filter((item) => item.key !== DOWNLOAD_FAILED.key).map((item) => ({
    ...item,
    state: "waiting" as const,
    note: "En attente",
  })),
];

/** The shortcuts of the « Prêt » step: the core's defaults. */
export const SHORTCUTS: readonly { label: string; keys: readonly string[] }[] = [
  { label: "Parler à Jarvis", keys: ["Ctrl", "Espace"] },
  { label: "Mettre en pause", keys: ["Ctrl", "Maj", "P"] },
  { label: "Arrêter Jarvis", keys: ["Ctrl", "Maj", "S"] },
];

/** The step named in an address, or the first one for an unknown name. */
export function stepFrom(value: string | null): StepKey {
  const found = ALL_STEPS.find((step) => step.key === value);
  return found?.key ?? "bienvenue";
}

/** The theme named in an address; the dark one for an unknown name. */
export function themeFrom(value: string | null): ThemeName {
  return value === "light" ? "light" : "dark";
}

/** The text of a step. */
export function stepOf(key: StepKey): MockupStep {
  const found = ALL_STEPS.find((step) => step.key === key);
  if (found === undefined) throw new Error(`unknown onboarding step ${key}`);
  return found;
}

/** Where a step or error case sits in the rail, 1 to 7. */
export function stepNumber(key: StepKey): number {
  return RAIL[key];
}

/** Whether a step is one of the four error cases. */
export function isError(key: StepKey): key is ErrorKey {
  return ERRORS.some((step) => step.key === key);
}

/** The step after this one, or `null` at the end. */
export function nextStep(key: StepKey): StepKey | null {
  return NEXT[key];
}

/** The step before this one, or `null` at the start. */
export function previousStep(key: StepKey): StepKey | null {
  return PREVIOUS[key];
}

/** The word of the button that leaves this step. */
export function nextLabel(key: StepKey): string {
  return NEXT_LABEL[key];
}

/** The word of the button that goes back from this step. */
export function previousLabel(key: StepKey): string {
  return PREVIOUS_LABEL[key];
}
