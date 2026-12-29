// The keyboard walk's list: each screen at a fixed instant of its demo, and
// the flows played on it with keys alone. A new screen adds its entry here.
// Rules on each field: `keyboard.rules.mjs` (`Walk`). `tab` presses Tab until
// the focused control's name holds the words; `sent` reads a command the demo
// sent (`src/lib/demo/announce.ts`). A flow ends on what its name promises, so
// that a key that does nothing fails it.

/** A screen walked at one instant, its name the demo's. */
const screen = (demo, t, more = {}) => ({ name: demo.replaceAll("_", "-"), demo, t, ...more });

/** `open` pressed with Enter shows `inside`, Escape closes it and the focus comes back. */
const opens = (name, open, inside) => ({
  name,
  steps: [{ tab: open }, { press: "Enter" }, { shown: inside }, { press: "Escape" }, { gone: inside }, { focus: open }],
});

const decided = (decision) => ({ type: "permission.decide", decision });

/** Each screen's own mark, to tell which one a key left on display. */
const SETTINGS = 'nav[aria-label="Réglages"]';
const HISTORY = 'nav[aria-label="Historique"]';

const fullscreen = (name, fixture, t, flows) => ({ name, demo: "fullscreen", t, query: { fixture }, flows });

/** @type {import("./keyboard.rules.mjs").Walk[]} */
export default [
  // First launch.
  ...["folder", "welcome", "machine", "model", "voice", "microphone", "download", "ready"].map((step) => ({
    name: `journey-${step}`,
    demo: "journey",
    query: { step },
    t: step === "ready" ? 5000 : 1600,
  })),
  // The steps' other states.
  ...[
    ["machine", "machine", "none"],
    ["model", "gguf", "bad"],
    ["voice", "voice", "missing"],
    ["microphone", "mic", "empty"],
    ["microphone", "mic", "failed"],
    ["microphone", "mic", "timeout"],
  ].map(([step, key, value]) => ({ name: `journey-${step}-${value}`, demo: "journey", query: { step, [key]: value }, t: 1600 })),
  screen("autostart_question", 800),
  {
    name: "journey-next",
    demo: "journey",
    query: { step: "welcome" },
    t: 1600,
    walk: false,
    flows: [{ name: "« Suivant » garde le focus", steps: [{ tab: "Suivant" }, { press: "Enter" }, { shown: "h1:has-text('La machine')" }, { kept: true }] }],
  },

  // Full screen.
  fullscreen("fullscreen-rest", "rest", 3000, [
    {
      name: "taper et envoyer",
      steps: [{ type: "bonjour" }, { press: "Enter" }, { sent: { type: "turn.submit" } }, { focus: "Écrire" }],
    },
    {
      name: "ouvrir la saisie avec Tab, envoyer",
      steps: [{ tab: "Écrire" }, { press: "Enter" }, { type: "bonjour" }, { press: "Enter" }, { sent: { type: "turn.submit" } }, { focus: "Écrire" }],
    },
    {
      name: "fermer la saisie",
      steps: [{ tab: "Écrire" }, { press: "Enter" }, { press: "Escape" }, { focus: "Écrire" }],
    },
    opens("aide", "Aide", ".help:not([hidden])"),
  ]),
  fullscreen("fullscreen-answer", "activity_turn", 12000, [
    opens("lire la réponse en grand", "Réponse de Jarvis", "dialog[open]"),
  ]),
  fullscreen("fullscreen-long-request", "long_request", 9000, []),
  fullscreen("fullscreen-stop", "typed_stop", 4000, [
    { name: "arrêter", steps: [{ tab: "Arrêter" }, { press: "Enter" }, { sent: { type: "turn.interrupt" } }, { kept: true }] },
  ]),
  fullscreen("fullscreen-failed", "failed_turn", 1500, []),
  fullscreen("fullscreen-activity", "activity_turn", 3000, []),
  fullscreen("fullscreen-recent-exchanges", "recent_exchanges", 2000, []),
  screen("edges", 1500),
  {
    name: "fullscreen-action",
    demo: "edges",
    query: { fixture: "action_cards" },
    t: 6000,
    flows: [{ name: "fermer la carte de l'action", steps: [{ tab: "Fermer" }, { press: "Enter" }, { gone: ".action-card" }, { focus: "h1 « Jarvis" }] }],
  },
  screen("notices_fullscreen", 3300),

  // The orb and what it shows.
  {
    name: "nav",
    demo: "nav",
    t: 0,
    walk: false,
    flows: [
      { name: "réglages puis Échap", steps: [{ tab: "Réglages" }, { press: "Enter" }, { shown: SETTINGS }, { press: "Escape" }, { gone: SETTINGS }, { focus: "h1 « Jarvis" }] },
      { name: "historique puis Échap", steps: [{ tab: "Historique" }, { press: "Enter" }, { shown: HISTORY }, { press: "Escape" }, { gone: HISTORY }, { focus: "h1 « Jarvis" }] },
      {
        name: "Échap vers l'orbe puis retour",
        steps: [{ press: "Escape" }, { shown: ".orb-window" }, { tab: "plein écran" }, { press: "Enter" }, { gone: ".orb-window" }, { tab: "Réglages" }],
      },
    ],
  },
  screen("reduced_notices", 3300, {
    flows: [
      {
        name: "menu de l'orbe",
        steps: [{ tab: "plein écran" }, { press: "Shift+F10" }, { shown: "[role=menu]" }, { press: "Escape" }, { gone: "[role=menu]" }, { focus: "plein écran" }],
      },
    ],
  }),
  screen("reduced_answer", 3000, {
    flows: [
      {
        name: "fermer la réponse",
        steps: [{ tab: "Fermer" }, { press: "Enter" }, { gone: ".reply" }],
      },
    ],
  }),

  // The confirmation card.
  ...["card_orb", "card_orb_untrusted", "card_orb_delete", "card_fullscreen"].map((demo) =>
    screen(demo, demo === "card_orb_delete" ? 1500 : 4000, {
      flows: [
        { name: "répondre « Lancer »", steps: [{ tab: "Lancer" }, { press: "Enter" }, { sent: decided("allow_once") }, { kept: true }] },
        { name: "répondre « Non »", steps: [{ tab: "« Non »" }, { press: "Enter" }, { sent: decided("deny") }, { kept: true }] },
        { name: "Échap refuse", steps: [{ press: "Escape" }, { sent: decided("deny") }] },
      ],
    }),
  ),

  // Settings.
  screen("settings", 0, {
    flows: [{ name: "changer de section", steps: [{ tab: "Général" }, { press: "Enter" }, { shown: "[aria-current=page]:has-text('Général')" }, { kept: true }] }],
  }),
  screen("settings_theme", 0, { name: "settings-general" }),
  screen("autostart_setting", 2500),
  screen("settings_theme_functions", 0, {
    flows: [opens("fenêtre « Ajouter une connexion »", "connexion", "dialog[open]")],
  }),
  screen("settings_voice", 3000),
  screen("settings_listening", 0),
  screen("settings_listening_wayland", 0),
  screen("settings_memory_edit", 0, {
    flows: [{ name: "annuler la correction", steps: [{ tab: "Annuler" }, { press: "Enter" }, { gone: "textarea" }, { kept: true }] }],
  }),
  screen("settings_privacy", 0),
  screen("settings_updates", 5000),
  screen("settings_missing", 0),
  screen("settings_connection", 2000),
  screen("settings_connection_rights", 2000),
  screen("settings_connection_address", 2000),
  screen("settings_connection_waiting", 2000),
  screen("settings_connection_ready", 2000),

  // History.
  screen("history", 0, {
    flows: [
      { name: "supprimer puis annuler", steps: [{ tab: "Supprimer" }, { press: "Enter" }, { tab: "Annuler" }, { press: "Enter" }, { gone: "button:has-text('Annuler')" }, { focus: "Supprimer" }] },
    ],
  }),
  screen("history_empty", 0),
  screen("history_unavailable", 0),
  screen("history_resume", 1500),
  screen("history_delete", 1500),

  // The functions' windows, each with the name of the icon that opens it.
  ...[
    ["function_window", "Rappels"],
    ["files_window", "Fichiers et écran"],
    ["mail_templates_window", "Modèles de mails"],
    ["notes_window", "Mes notes"],
    ["function_window_study", "Révisions"],
  ].map(([demo, icon]) =>
    screen(demo, 0, {
      flows: [{ name: "fermer la fenêtre rend le focus à son icône", steps: [{ tab: "Fermer" }, { press: "Enter" }, { gone: "[role=dialog]" }, { focus: icon }] }],
    }),
  ),
  screen("function_window_top", 0),
  screen("function_window_right", 0),

  // Popups.
  screen("popup_web", 2600),
  screen("popup_office", 4000),
];
