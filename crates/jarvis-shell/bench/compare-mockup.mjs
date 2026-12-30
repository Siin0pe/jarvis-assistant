// The validated mockup's states, reached through its "Simuler" panel and its
// own controls, as action scripts. The bench runs them in a browser with a
// fixed clock and Math.random, so an image and a measure are the same each
// run. Actions:
// - a number waits that many ms on the mockup clock;
// - `@action|arg` clicks `#app [data-act][data-arg]` (arg optional);
// - `!Combo` presses a key on the page;
// - `#say:text` fills the entry;
// - `%` attaches two placeholder files;
// - `~selector` right-clicks an element;
// - any other string clicks a Simuler button with that `data-arg`.

/**
 * The fixed instant of the mockup's clock: the Tuesday, 1 December 2026, 09:42
 * in Paris that the HUD demos show (`EdgesDemo.svelte`), so clocks and dates
 * hold the same text on both sides.
 */
export const MOCKUP_TIME = new Date("2026-12-01T08:42:00Z");

/** Every mockup state the zones ask for. */
export const MOCKUP_STATES = Object.freeze({
  rest: [],
  listening: ["listen"],
  live: ["say:Quelle heure est-il ?", 1300],
  thinking: ["say:Cherche les derniers résultats du build et résume-moi les erreurs", 4000],
  activity: ["say:Cherche les derniers résultats du build et résume-moi les erreurs", 5600],
  speaking: ["say:Cherche les derniers résultats du build et résume-moi les erreurs", 7000],
  answer: ["say:Cherche les derniers résultats du build et résume-moi les erreurs", 30000],
  long: ["say:Détaille les erreurs du build", 40000],
  "sources-popup": ["say:Cherche les derniers résultats du build et résume-moi les erreurs", 30000, "@panel|web"],
  "answer-popup": ["say:Détaille les erreurs du build", 40000, "@panel|answer"],
  card: ["say:Lance les tests de l'API", 5000],
  "card-risky": ["say:Supprime mon brouillon", 5000],
  "card-outside": ["say:Envoie la réponse à Paul", 5000],
  failed: ["fail", 3000],
  reminder: ["ring", 500],
  notices: ["ring", "upd", "warn", "err", 500],
  update: ["upd", 500],
  offline: ["offline", 200],
  starting: ["model:starting", 200],
  downloading: ["model:downloading", 200],
  down: ["model:down", 200],
  nomic: ["mic:none", 200],
  voicefail: ["mic:fail", 200],
  muted: ["@mic", 200],
  soundoff: ["@sound", 200],
  ptt: ["ptt", 200],
  paused: ["say:Quelle heure est-il ?", 1300, "!Control+Shift+P", 200],
  minimal: ["min", 200],
  help: ["@help", 400],
  typing: ["#say:Rappelle-moi", 200],
  files: ["%", 200],
  "fn-rappels": ["@panel|fn:rappels", 400],
  "fn-notes": ["@panel|fn:notes", 400],
  "fn-mails": ["@panel|fn:mails", 400],
  "fn-revisions": ["@panel|fn:revisions", 400],
  "fn-fichiers": ["@panel|fn:fichiers", 400],
  "file-change": ["say:Modifie le délai dans config", 20000, "@panel|result", 400],
  office: ["say:Mets à jour le rapport Word", 20000, "@panel|result", 400],
  orb: ["view:orb", 300],
  "orb-menu": ["view:orb", 300, "~.orbbtn", 300],
  "orb-card": ["view:orb", "say:Lance les tests de l'API", 5000],
  "orb-answer": ["view:orb", "say:Quelle heure est-il ?", 9000],
  "orb-notices": ["view:orb", "ring", "upd", "warn", "err", 500],
  "bar-top": ["view:settings", "@section|affichage", 100, "@set|cote|Haut", "view:main", 300],
  "bar-right": ["view:settings", "@section|affichage", 100, "@set|cote|Droite", "view:main", 300],
  "bar-top-fn": ["view:settings", "@section|affichage", 100, "@set|cote|Haut", "view:main", 300, "@panel|fn:rappels", 400],
  "bar-right-fn": ["view:settings", "@section|affichage", 100, "@set|cote|Droite", "view:main", 300, "@panel|fn:rappels", 400],
  ...Object.fromEntries(
    ["fonctions", "general", "affichage", "modele", "ecoute", "maj", "confidentialite"].map((section) => [
      `settings-${section}`,
      ["view:settings", `@section|${section}`, 300],
    ]),
  ),
  "settings-fn-open": ["view:settings", "@section|fonctions", "@fnopen|fichiers", 300],
  "settings-connect": ["view:settings", "@section|fonctions", "@connect", 300],
  "settings-notice": ["view:settings", "err", 300],
  history: ["hist2", 300],
  "history-delete": ["hist2", "@delask", 300],
  "history-empty": ["hist:empty", 300],
  "history-broken": ["hist:broken", 300],
  ...Object.fromEntries(
    [0, 1, 2, 3, 4, 5, 6, 7].map((step) => [
      `journey-${step}`,
      ["journey", ...Array(Math.min(step, 6)).fill("@nextstep"), ...(step === 7 ? [40000, "@nextstep"] : []), 300],
    ]),
  ),
});
