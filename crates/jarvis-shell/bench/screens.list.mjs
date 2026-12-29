// The capture bench's list: every screen, flow and instant that
// `npm run screens` captures. Each screen the HUD gains adds its entry here.
// Rules on each field: `list.mjs` (`Entry`).
//
// - `demo` and `t` make the address `/?demo=<demo>&t=<t>`: a still capture is
//   always taken at a fixed instant of the demo clock.
// - `mockup` crops a region of a board of `docs/design/mockups/`, in the
//   board's own pixels (1223 px wide for a 1440 px screen), to set beside the
//   capture.
// - `animation` steps the demo clock frame by frame into a GIF.
// - `tickets` lists where the images are posted (`npm run screens:publish`).

/** The whole full screen board, for the screens that fill it. */
const FULL_BOARD = Object.freeze({ board: "01-plein-ecran.png", x: 0, y: 0, width: 1223, height: 764 });
/** The whole full screen board (`01-plein-ecran.png`). */
const FULL_SCREEN = { board: "01-plein-ecran.png", x: 0, y: 0, width: 1223, height: 764 };

/** The journey's eight steps, as `OnboardingStep` ids and the rail's words. */
const JOURNEY_STEPS = Object.freeze([
  ["folder", "Le dossier"],
  ["welcome", "Bienvenue"],
  ["machine", "La machine"],
  ["model", "Le modèle"],
  ["voice", "Langue et voix"],
  ["microphone", "Le micro"],
  ["download", "Le téléchargement"],
  ["ready", "Prêt"],
]);

/** @type {import("./list.mjs").Entry[]} */
export default [
  {
    name: "tokens",
    title: "Jetons de design (?demo=tokens), face à la planche plein écran",
    demo: "tokens",
    t: 0,
    mockup: FULL_SCREEN,
    tickets: ["JAR-132", "JAR-134"],
  },
  // The first-launch journey's frame: its eight steps, still empty
  // of controls, in both themes. The line of the language model's download
  // is carried on « Langue et voix » and « Le micro », from `models.state`;
  // « Prêt » is taken at the end of the demo stream, its models installed,
  // with the user's shortcuts.
  ...JOURNEY_STEPS.flatMap(([step, label]) => {
    // The steps that carry their own content.
    const tickets =
      step === "folder"
        ? ["JAR-263", "JAR-516"]
        : step === "welcome"
        ? ["JAR-263", "JAR-264"]
        : step === "machine"
          ? ["JAR-263", "JAR-264", "JAR-434"]
          : step === "model"
          ? ["JAR-263", "JAR-265"]
          : step === "voice"
            ? ["JAR-263", "JAR-266"]
            : step === "microphone"
              ? ["JAR-263", "JAR-267"]
              : step === "download"
                ? ["JAR-263", "JAR-268"]
                : step === "ready"
                  ? ["JAR-263", "JAR-269"]
                  : ["JAR-263"];
    return [
      {
        name: `journey-${step}`,
        title: `Accueil · ${label} (?demo=journey&step=${step})`,
        demo: "journey",
        query: { step },
        t: step === "ready" ? 5000 : 1600,
        tickets,
      },
      {
        name: `journey-light-${step}`,
        title: `Accueil · ${label}, en thème clair (?demo=journey&step=${step}&theme=light)`,
        demo: "journey",
        query: { step, theme: "light" },
        t: step === "ready" ? 5000 : 1600,
        tickets,
      },
    ];
  }),
  // The machine step's three cases, each from the core's state:
  // no NVIDIA card (a processor that gives no core count), a memory under
  // the smallest model, an old driver.
  ...[
    ["none", "sans carte NVIDIA"],
    ["small", "mémoire sous le plus petit modèle"],
    ["old", "pilote trop ancien"],
  ].flatMap(([machine, label]) => [
    {
      name: `journey-machine-${machine}`,
      title: `Accueil · La machine, ${label} (?demo=journey&step=machine&machine=${machine})`,
      demo: "journey",
      query: { step: "machine", machine },
      t: 1600,
      tickets: ["JAR-264", "JAR-434"],
    },
    {
      name: `journey-light-machine-${machine}`,
      title: `Accueil · La machine, ${label}, en thème clair (?demo=journey&step=machine&machine=${machine}&theme=light)`,
      demo: "journey",
      query: { step: "machine", machine, theme: "light" },
      t: 1600,
      tickets: ["JAR-264", "JAR-434"],
    },
  ]),
  // « Prêt » when the microphone step was passed without one « Jarvis »:
  // the step says the wake word was not tried.
  ...[
    ["", "le mot-clé non essayé"],
    ["&theme=light", "le mot-clé non essayé, en thème clair"],
  ].map(([theme, label]) => ({
    name: `journey-ready-passed${theme === "" ? "" : "-light"}`,
    title: `Accueil · Prêt : ${label} (?demo=journey&wake=passed${theme})`,
    demo: "journey",
    query: { wake: "passed", ...(theme === "" ? {} : { theme: "light" }) },
    t: 5000,
    tickets: ["JAR-269"],
  })),
  // The microphone step's own states, in both themes: the system
  // default with its level (« journey-microphone » above), a USB headset the
  // core recorded, one « Jarvis » heard, the 8 s wait elapsed, and a machine
  // with no microphone.
  ...[
    ["chosen", "le casque USB choisi"],
    ["heard", "« Jarvis » entendu"],
    ["timeout", "le délai écoulé, réessayer ou passer"],
    ["empty", "aucun micro"],
    ["failed", "les micros illisibles"],
  ].flatMap(([mic, label]) => [
    {
      name: `journey-microphone-${mic}`,
      title: `Accueil · Le micro : ${label} (?demo=journey&step=microphone&mic=${mic})`,
      demo: "journey",
      query: { step: "microphone", mic },
      t: 1600,
      tickets: ["JAR-267"],
    },
    {
      name: `journey-light-microphone-${mic}`,
      title: `Accueil · Le micro, en thème clair : ${label} (?demo=journey&step=microphone&mic=${mic}&theme=light)`,
      demo: "journey",
      query: { step: "microphone", mic, theme: "light" },
      t: 1600,
      tickets: ["JAR-267"],
    },
  ]),
  // The microphone step while the heavy recognition model downloads, and
  // once it is in: the rail's download bar, the list's « en cours », and the
  // line under the bar until Jarvis can hear his name.
  ...[
    ["heavy", "le modèle lourd en téléchargement"],
    ["installed", "le modèle lourd installé"],
  ].flatMap(([recognition, label]) => [
    {
      name: `journey-microphone-recognition-${recognition}`,
      title: `Accueil · Le micro : ${label} (?demo=journey&step=microphone&recognition=${recognition})`,
      demo: "journey",
      query: { step: "microphone", recognition },
      t: 1600,
      tickets: ["JAR-436"],
    },
    {
      name: `journey-light-microphone-recognition-${recognition}`,
      title: `Accueil · Le micro, en thème clair : ${label} (?demo=journey&step=microphone&recognition=${recognition}&theme=light)`,
      demo: "journey",
      query: { step: "microphone", recognition, theme: "light" },
      t: 1600,
      tickets: ["JAR-436"],
    },
  ]),
  // The download step's own states, in both themes: reading the
  // models, a pause at the byte kept, a failed model with its own
  // « Réessayer », and the end where the frame's « Suivant » opens.
  ...[
    ["checking", 0, "avant le premier octet"],
    ["paused", 2200, "en pause, au même octet"],
    ["failed", 3000, "un modèle en échec, « Réessayer »"],
    ["ready", 5000, "tout est installé"],
  ].flatMap(([state, t, label]) => [
    {
      name: `journey-download-${state}`,
      title: `Accueil · Le téléchargement : ${label} (?demo=journey&step=download)`,
      demo: "journey",
      query: { step: "download" },
      t,
      tickets: ["JAR-268"],
    },
    {
      name: `journey-light-download-${state}`,
      title: `Accueil · Le téléchargement, en thème clair : ${label} (?demo=journey&step=download&theme=light)`,
      demo: "journey",
      query: { step: "download", theme: "light" },
      t,
      tickets: ["JAR-268"],
    },
  ]),
  // « Le modèle »: the card's proposal, another recorded choice, a
  // 4 GB card where every larger model says why it does not fit, a GGUF file
  // brought at an earlier launch, and a file the core refuses.
  ...[
    { suffix: "model-chosen", more: { step: "model", chosen: "1" }, what: "un autre choix enregistré" },
    { suffix: "model-small", more: { step: "model", card: "4" }, what: "une carte de 4 Go, les modèles trop gros" },
    { suffix: "model-custom", more: { step: "model", custom: "1" }, what: "un modèle GGUF apporté" },
    { suffix: "model-refused", more: { step: "model", gguf: "bad" }, what: "un fichier qui n'est pas un GGUF, refusé" },
  ].flatMap(({ suffix, more, what }) => {
    const address = new URLSearchParams(more).toString();
    return [
      {
        name: `journey-${suffix}`,
        title: `Accueil · Le modèle, ${what} (?demo=journey&${address})`,
        demo: "journey",
        query: more,
        t: 1600,
        tickets: ["JAR-265"],
      },
      {
        name: `journey-light-${suffix}`,
        title: `Accueil · Le modèle, ${what}, en thème clair (?demo=journey&${address}&theme=light)`,
        demo: "journey",
        query: { ...more, theme: "light" },
        t: 1600,
        tickets: ["JAR-265"],
      },
    ];
  }),
  // « Le modèle » on a large and a small screen, the other models folded
  // and open: one scroll area, its bar along the window's edge.
  ...[
    { width: 1920, height: 1080 },
    { width: 1366, height: 768 },
  ].flatMap((viewport) =>
    [
      { suffix: "folded", more: { step: "model" }, what: "les autres modèles repliés" },
      { suffix: "open", more: { step: "model", chosen: "1" }, what: "les autres modèles dépliés" },
    ].map(({ suffix, more, what }) => ({
      name: `journey-model-${viewport.width}-${suffix}`,
      title: `Accueil · Le modèle en ${viewport.width} × ${viewport.height}, ${what} (?demo=journey&${new URLSearchParams(more)})`,
      demo: "journey",
      query: more,
      t: 1600,
      viewport,
      tickets: ["JAR-435"],
    })),
  ),
  // « Langue et voix »: the English choice, a voice still to
  // download and one the list no longer has.
  ...[
    { suffix: "voice-en", more: { lang: "en" }, what: "l'anglais choisi" },
    { suffix: "voice-missing", more: { voice: "missing" }, what: "une voix encore à télécharger" },
    { suffix: "voice-absent", more: { voice: "absent" }, what: "une voix que la liste n'a plus" },
  ].flatMap(({ suffix, more, what }) => {
    const address = new URLSearchParams({ step: "voice", ...more }).toString();
    return [
      {
        name: `journey-${suffix}`,
        title: `Accueil · Langue et voix, ${what} (?demo=journey&${address})`,
        demo: "journey",
        query: { step: "voice", ...more },
        t: 1600,
        tickets: ["JAR-266"],
      },
      {
        name: `journey-light-${suffix}`,
        title: `Accueil · Langue et voix, ${what}, en thème clair (?demo=journey&${address}&theme=light)`,
        demo: "journey",
        query: { step: "voice", ...more, theme: "light" },
        t: 1600,
        tickets: ["JAR-266"],
      },
    ];
  }),
  {
    // A trial GIF until the screens exist: the store's state while a whole
    // turn is replayed (the answer arrives word by word).
    name: "full-turn",
    title: "Tour complet rejoué (?demo=full_turn)",
    demo: "full_turn",
    t: 3790,
    animation: { fromMs: 0, durationMs: 4000, fps: 15 },
    tickets: ["JAR-134"],
  },
  // The popup frame of each surface, at rest (opened at 0.3 s,
  // entered by 1 s), beside its mockup. Two GIFs show the open and the close, modal and not.
  // The web search popup: at rest once its sources are in
  // (2.5 s), then with the second citation pointed at, its source put
  // forward; the GIF runs its whole timeline (`WEB_TIMELINE`): the entry,
  // the sources one after another, each citation pointed at, the close.
  {
    name: "popup-web",
    title: "Recherche web : réponse et sources (?demo=popup_web)",
    demo: "popup_web",
    t: 2600,
    mockup: { board: "05-popups-web-ecran-fichiers.png", x: 0, y: 0, width: 1223, height: 764 },
    animation: { fromMs: 0, durationMs: 6000, fps: 15 },
    tickets: ["JAR-160", "JAR-161"],
  },
  {
    name: "popup-web-cite",
    title: "Recherche web : un renvoi pointé met sa source en avant (?demo=popup_web)",
    demo: "popup_web",
    t: 3600,
    mockup: { board: "05-popups-web-ecran-fichiers.png", x: 0, y: 0, width: 1223, height: 764 },
    tickets: ["JAR-161"],
  },
  // The Office cards, beside where Word stands: the changes come
  // in one after another, then the render's card.
  {
    name: "popup-office",
    title: "Modifications Office et vérification par rendu (?demo=popup_office)",
    demo: "popup_office",
    t: 4000,
    mockup: { board: "06-popups-mail-office.png", x: 0, y: 776, width: 1223, height: 764 },
    animation: { fromMs: 0, durationMs: 4200, fps: 15 },
    tickets: ["JAR-163"],
  },
  {
    // Mockup 02: « Lancer npm test » by the orb, the voice listening.
    name: "card-orb",
    title: "Carte d'accord près de l'orbe : commande système, voix à l'écoute (?demo=card_orb)",
    demo: "card_orb",
    t: 4000,
    mockup: { board: "02-mode-reduit.png", x: 0, y: 0, width: 1223, height: 764 },
    // Opens on `permission.request` (1.9 s), leaves on `permission.decision` (5.2 s).
    animation: { fromMs: 1500, durationMs: 4500, fps: 15 },
    tickets: ["JAR-147"],
  },
  {
    name: "card-orb-untrusted",
    title: "Carte d'accord après un texte venu de l'extérieur, « Toujours » proposé (?demo=card_orb_untrusted)",
    demo: "card_orb_untrusted",
    t: 4000,
    mockup: { board: "02-mode-reduit.png", x: 0, y: 0, width: 1223, height: 764 },
    tickets: ["JAR-147"],
  },
  {
    name: "card-orb-delete",
    title: "Carte d'accord d'une suppression, voix coupée (?demo=card_orb_delete)",
    demo: "card_orb_delete",
    t: 1500,
    mockup: { board: "02-mode-reduit.png", x: 0, y: 0, width: 1223, height: 764 },
    tickets: ["JAR-147"],
  },
  {
    name: "card-fullscreen",
    title: "Carte d'accord dans le plein écran (?demo=card_fullscreen)",
    demo: "card_fullscreen",
    t: 4000,
    mockup: { board: "01-plein-ecran.png", x: 0, y: 0, width: 1223, height: 764 },
    tickets: ["JAR-147"],
  },
  {
    // The mockup's instant: « 20 secondes de », the last word fading in.
    name: "fullscreen-answer",
    title: "Plein écran : demande et réponse mot à mot (?demo=fullscreen&fixture=answer_stream)",
    demo: "fullscreen",
    query: { fixture: "answer_stream" },
    t: 3030,
    mockup: { board: "01-plein-ecran.png", x: 0, y: 560, width: 1223, height: 204 },
    animation: { fromMs: 1100, durationMs: 3000, fps: 20 },
    tickets: ["JAR-143"],
  },
  {
    name: "fullscreen-receipt",
    title: "Plein écran : le reçu d'une action, sous la réponse (?demo=fullscreen&fixture=permission_ask)",
    demo: "fullscreen",
    query: { fixture: "permission_ask" },
    t: 20000,
    tickets: ["JAR-518"],
  },
  {
    // The request being spoken, before its turn starts.
    name: "fullscreen-live-transcript",
    title: "Plein écran : la demande en cours pendant la phrase (?demo=fullscreen&fixture=live_transcript)",
    demo: "fullscreen",
    query: { fixture: "live_transcript" },
    t: 1500,
    mockup: { board: "01-plein-ecran.png", x: 0, y: 560, width: 1223, height: 204 },
    tickets: ["JAR-539"],
  },
  {
    name: "fullscreen-long-answer",
    title: "Plein écran : une longue réponse défile, Markdown en texte simple (?demo=fullscreen&fixture=long_answer)",
    demo: "fullscreen",
    query: { fixture: "long_answer" },
    t: 9000,
    mockup: { board: "01-plein-ecran.png", x: 0, y: 560, width: 1223, height: 204 },
    tickets: ["JAR-143"],
  },
  {
    // A spoken request of four lines and an answer still written:
    // each in its own box, the answer on its last line.
    name: "fullscreen-long-request",
    title: "Plein écran : une longue demande et une longue réponse, chacune dans sa zone (?demo=fullscreen&fixture=long_request)",
    demo: "fullscreen",
    query: { fixture: "long_request" },
    t: 9000,
    viewport: { width: 1920, height: 1080 },
    tickets: ["JAR-237"],
  },
  {
    name: "fullscreen-long-request-1280",
    title: "Plein écran 1280 × 800 : une longue demande et une longue réponse (?demo=fullscreen&fixture=long_request)",
    demo: "fullscreen",
    query: { fixture: "long_request" },
    t: 9000,
    viewport: { width: 1280, height: 800 },
    tickets: ["JAR-237"],
  },
  {
    // Typed from 0.72 s, sent at 3 s, stopped by « Arrêter » at 4.71 s.
    name: "fullscreen-typed-stop",
    title: "Plein écran : saisie au clavier, puis « Arrêter » (?demo=fullscreen&fixture=typed_stop)",
    demo: "fullscreen",
    query: { fixture: "typed_stop" },
    t: 5200,
    mockup: { board: "01-plein-ecran.png", x: 0, y: 560, width: 1223, height: 204 },
    animation: { fromMs: 0, durationMs: 6000, fps: 15 },
    tickets: ["JAR-143"],
  },
  {
    // Two files attached, the request nearly typed; then sent.
    name: "fullscreen-attached-typing",
    title: "Plein écran 1280 × 800 : deux fichiers joints à une demande en cours (?demo=fullscreen&fixture=attached_files)",
    demo: "fullscreen",
    query: { fixture: "attached_files" },
    t: 2700,
    viewport: { width: 1280, height: 800 },
    tickets: ["JAR-465"],
  },
  {
    name: "fullscreen-attached",
    title: "Plein écran : la réponse à une demande avec deux fichiers joints (?demo=fullscreen&fixture=attached_files)",
    demo: "fullscreen",
    query: { fixture: "attached_files" },
    t: 5200,
    tickets: ["JAR-465"],
  },
  {
    name: "fullscreen-minimal",
    title: "Plein écran : la vue épurée, l'orbe, la demande et la réponse (?demo=fullscreen&fixture=answer_stream&minimal=1)",
    demo: "fullscreen",
    query: { fixture: "answer_stream", minimal: "1" },
    t: 3030,
    tickets: ["JAR-545"],
  },
  {
    name: "fullscreen-failed",
    title: "Plein écran : un tour en échec (?demo=fullscreen&fixture=failed_turn)",
    demo: "fullscreen",
    query: { fixture: "failed_turn" },
    t: 1500,
    mockup: { board: "01-plein-ecran.png", x: 0, y: 560, width: 1223, height: 204 },
    tickets: ["JAR-143"],
  },
  {
    name: "fullscreen-suggestions",
    title: "Plein écran : suggestions de demandes sous la réponse au repos (?demo=edges&fixture=long_answer&accounts=1)",
    demo: "edges",
    query: { fixture: "long_answer", accounts: "1" },
    t: 6000,
    tickets: ["JAR-544"],
  },
  {
    name: "fullscreen-suggestions-960",
    title: "Plein écran 960 × 600 : suggestions sous la plus longue réponse, sans recouvrir le pied (?demo=edges&fixture=long_answer&accounts=1)",
    demo: "edges",
    query: { fixture: "long_answer", accounts: "1" },
    t: 6000,
    viewport: { width: 960, height: 600 },
    tickets: ["JAR-544"],
  },
  {
    // The web search runs; the bar holds the three plugins with a window, so
    // the web search has no icon there.
    name: "edges-full",
    title: "Plein écran : en-tête, horloge, fonctions et télémétrie (?demo=edges)",
    demo: "edges",
    t: 1500,
    mockup: FULL_BOARD,
    animation: { fromMs: 0, durationMs: 4000, fps: 15 },
    tickets: ["JAR-145"],
  },
  {
    name: "edges-bare",
    title: "Plein écran sans plugins : aucune puce, les deux icônes du coin (?demo=edges_bare)",
    demo: "edges_bare",
    t: 1500,
    mockup: FULL_BOARD,
    tickets: ["JAR-145"],
  },
  {
    name: "edges-starting",
    title: "Plein écran : le modèle démarre, télémétrie inconnue (?demo=edges_starting)",
    demo: "edges_starting",
    t: 2000,
    mockup: FULL_BOARD,
    animation: { fromMs: 500, durationMs: 6000, fps: 15 },
    tickets: ["JAR-145"],
  },
  {
    name: "edges-down",
    title: "Plein écran : le modèle est en panne (?demo=edges_down)",
    demo: "edges_down",
    t: 2500,
    mockup: FULL_BOARD,
    tickets: ["JAR-145"],
  },
  // The large clock on the top left, corner actions on the top right,
  // panels kept under 181 px on screen: 960 × 600 with each side of the
  // function bar, 1280 × 800 with links drawn, and the light theme.
  ...[
    ["left", "barre à gauche"],
    ["top", "barre en haut"],
    ["right", "barre à droite"],
  ].map(([bar, label]) => ({
    name: bar === "left" ? "edges-960" : `edges-960-${bar}`,
    title: `Plein écran 960 × 600 : grande horloge, panneaux et ${label} (?demo=edges&fixture=activity_turn&bar=${bar})`,
    demo: "edges",
    query: { fixture: "activity_turn", bar },
    t: 3000,
    viewport: { width: 960, height: 600 },
    tickets: ["JAR-541"],
  })),
  {
    name: "edges-1280",
    title: "Plein écran 1280 × 800 : grande horloge, panneaux et liens (?demo=edges&fixture=activity_turn&bar=left)",
    demo: "edges",
    query: { fixture: "activity_turn", bar: "left" },
    t: 3000,
    viewport: { width: 1280, height: 800 },
    tickets: ["JAR-541"],
  },
  {
    name: "edges-light",
    title: "Plein écran en thème clair : grande horloge, icônes à droite et panneaux (?demo=edges&fixture=activity_turn&theme=light)",
    demo: "edges",
    query: { fixture: "activity_turn", theme: "light" },
    t: 3000,
    tickets: ["JAR-541"],
  },
  {
    name: "edges-960-light",
    title: "Plein écran 960 × 600 en thème clair : grande horloge et panneaux (?demo=edges&fixture=activity_turn&theme=light)",
    demo: "edges",
    query: { fixture: "activity_turn", theme: "light" },
    t: 3000,
    viewport: { width: 960, height: 600 },
    tickets: ["JAR-541"],
  },
  // The large card of each action, over the core: each state in both themes,
  // its coming in and its change to done, and the small window's own layout.
  ...[
    ["running", "en cours", 2000],
    ["done", "faite", 6000],
    ["refused", "refusée", 13500],
    ["failed", "échouée", 19500],
  ].flatMap(([state, label, t]) =>
    ["dark", "light"].map((theme) => ({
      name: theme === "dark" ? `action-${state}` : `action-${state}-light`,
      title: `Grande carte d'une action ${label}, thème ${theme === "dark" ? "sombre" : "clair"} (?demo=edges&fixture=action_cards)`,
      demo: "edges",
      query: { fixture: "action_cards", theme },
      t,
      ...(state === "running" && theme === "dark" ? { animation: { fromMs: 700, durationMs: 3000, fps: 15 } } : {}),
      tickets: ["JAR-531"],
    })),
  ),
  ...["left", "top"].map((bar) => ({
    name: `action-960-${bar}`,
    title: `Grande carte d'une action sur un écran de 960 × 600, barre ${bar === "left" ? "à gauche" : "en haut"} (?demo=edges&fixture=action_cards)`,
    demo: "edges",
    query: { fixture: "action_cards", bar },
    t: 19500,
    viewport: { width: 960, height: 600 },
    tickets: ["JAR-531"],
  })),
  {
    name: "action-1280-account",
    title: "Grande carte d'une action sur un compte lié, 1280 × 800 (?demo=edges&fixture=action_cards&accounts=1)",
    demo: "edges",
    query: { fixture: "action_cards", accounts: "1" },
    t: 28000,
    viewport: { width: 1280, height: 800 },
    tickets: ["JAR-531"],
  },
  {
    name: "edges-upcoming",
    title: "Plein écran 960 × 600 : le prochain rappel sous la date (?demo=edges&fixture=upcoming_reminder)",
    demo: "edges",
    query: { fixture: "upcoming_reminder" },
    t: 1000,
    viewport: { width: 960, height: 600 },
    tickets: ["JAR-543"],
  },
  {
    name: "edges-weather",
    title: "Plein écran 960 × 600 : la météo sous la date (?demo=edges&fixture=weather_reading)",
    demo: "edges",
    query: { fixture: "weather_reading" },
    t: 1000,
    viewport: { width: 960, height: 600 },
    tickets: ["JAR-542"],
  },
  {
    name: "fullscreen-recent-exchanges",
    title: "Plein écran : derniers échanges affichés à droite (?demo=fullscreen&fixture=recent_exchanges)",
    demo: "fullscreen",
    query: { fixture: "recent_exchanges" },
    t: 2000,
    tickets: ["JAR-571"],
  },
  {
    name: "fullscreen-recent-exchanges-faded",
    title: "Plein écran : derniers échanges effacés après 1 minute, poignée visible (?demo=fullscreen&fixture=recent_exchanges)",
    demo: "fullscreen",
    query: { fixture: "recent_exchanges" },
    t: 65000,
    tickets: ["JAR-571"],
  },
  {
    name: "fullscreen-recent-exchanges-light",
    title: "Plein écran en thème clair : derniers échanges à droite (?demo=edges&fixture=recent_exchanges&theme=light)",
    demo: "edges",
    query: { fixture: "recent_exchanges", theme: "light" },
    t: 2000,
    tickets: ["JAR-571"],
  },
  {
    name: "fullscreen-recent-exchanges-960",
    title: "Plein écran 960 × 600 : poignée seule sous 1152 px (?demo=edges&fixture=recent_exchanges)",
    demo: "edges",
    query: { fixture: "recent_exchanges" },
    t: 2000,
    viewport: { width: 960, height: 600 },
    tickets: ["JAR-571"],
  },
  {
    // A written answer after a minute of ticks: the curves of the CPU, the
    // GPU and the speed, the figures live.
    name: "edges-indicators",
    title: "Plein écran : CPU, GPU et débit pendant une réponse (?demo=edges_indicators)",
    demo: "edges_indicators",
    t: 59_000,
    mockup: FULL_BOARD,
    animation: { fromMs: 55_000, durationMs: 6000, fps: 15 },
    tickets: ["JAR-195"],
  },
  {
    // A window smaller than the mockup's: the indicators stay clear of the answer.
    name: "edges-indicators-small",
    title: "Plein écran 1280 × 800 : les indicateurs sous la réponse (?demo=edges_indicators)",
    demo: "edges_indicators",
    t: 59_000,
    viewport: { width: 1280, height: 800 },
    tickets: ["JAR-195"],
  },
  {
    // The longest answer box against the two lines of telemetry.
    name: "edges-long-answer",
    title: "Plein écran 1280 × 800 : une réponse longue au-dessus de la télémétrie (?demo=fullscreen)",
    demo: "fullscreen",
    t: 12_000,
    query: { fixture: "long_answer" },
    viewport: { width: 1280, height: 800 },
    tickets: ["JAR-195"],
  },
  {
    name: "reduced-notices",
    title: "Notices empilées près de l'orbe, la plus ancienne repliée (?demo=reduced_notices)",
    demo: "reduced_notices",
    t: 3300,
    mockup: { board: "02-mode-reduit.png", x: 0, y: 0, width: 1223, height: 764 },
    animation: { fromMs: 0, durationMs: 6000, fps: 15 },
    tickets: ["JAR-148"],
  },
  {
    name: "notices-fullscreen",
    title: "Notices en plein écran, avec les boutons du plugin (?demo=notices_fullscreen)",
    demo: "notices_fullscreen",
    t: 3300,
    mockup: { board: "01-plein-ecran.png", x: 0, y: 0, width: 1223, height: 764 },
    tickets: ["JAR-148"],
  },
  {
    name: "notices-fullscreen-actions",
    title: "Rappel d'un plugin en plein écran, avec son bouton (?demo=notices_fullscreen)",
    demo: "notices_fullscreen",
    t: 600,
    tickets: ["JAR-148"],
  },
  {
    name: "settings-model",
    title: "Réglages · Modèle et voix (?demo=settings), face à la planche Réglages",
    demo: "settings",
    t: 0,
    mockup: { board: "03-reglages.png", x: 0, y: 776, width: 1223, height: 764 },
    tickets: ["JAR-150", "JAR-151", "JAR-441"],
  },
  {
    // « Lecture de l'écran » under the profiles, in the light theme the
    // `theme_switch` stream holds from 1 s to 4 s.
    name: "settings-model-light",
    title: "Réglages · Modèle et « Lecture de l'écran », en thème clair (?demo=settings_theme_model)",
    demo: "settings_theme_model",
    t: 2000,
    tickets: ["JAR-441"],
  },
  {
    // « Contexte » sits below the profile cards: the demo scrolls to it.
    name: "settings-context",
    title: "Réglages · Modèle : « Contexte » (?demo=settings_context)",
    demo: "settings_context",
    t: 500,
    tickets: ["JAR-586"],
  },
  {
    name: "settings-context-light",
    title: "Réglages · Modèle : « Contexte », en thème clair (?demo=settings_context)",
    demo: "settings_context",
    t: 2000,
    tickets: ["JAR-586"],
  },
  {
    // A switch from Standard to Léger: the server restarts (`model.health`),
    // the graphics memory follows `telemetry.tick`, then `profile.changed`
    // moves « Actif ».
    name: "settings-switch",
    title: "Réglages · changement de profil, le modèle redémarre (?demo=settings)",
    demo: "settings",
    t: 2000,
    animation: { fromMs: 500, durationMs: 5000, fps: 15 },
    tickets: ["JAR-150"],
  },
  {
    // The microphone's buttons by « Écrire »: ready « Parler », cut from 1 s
    // to 2.5 s, open again, then in push to talk from 4 s with the button to
    // hold.
    name: "microphone",
    title: "Micro coupé, rétabli, puis appuyer pour parler (?demo=fullscreen&fixture=microphone_modes)",
    demo: "fullscreen",
    query: { fixture: "microphone_modes" },
    t: 1500,
    mockup: FULL_SCREEN,
    animation: { fromMs: 0, durationMs: 5000, fps: 15 },
    tickets: ["JAR-510", "JAR-572"],
  },
  {
    name: "microphone-talk",
    title: "Bouton « Parler » prêt à côté de la coupure du micro (?demo=fullscreen&fixture=microphone_modes)",
    demo: "fullscreen",
    query: { fixture: "microphone_modes" },
    t: 0,
    mockup: FULL_SCREEN,
    tickets: ["JAR-572"],
  },
  {
    name: "microphone-talk-1280",
    title: "Plein écran 1280 × 800 : bouton « Parler » et télémétrie (?demo=fullscreen&fixture=microphone_modes)",
    demo: "fullscreen",
    query: { fixture: "microphone_modes" },
    t: 0,
    viewport: { width: 1280, height: 800 },
    tickets: ["JAR-572"],
  },
  {
    name: "microphone-push-to-talk",
    title: "Appuyer pour parler : le bouton à maintenir (?demo=fullscreen&fixture=microphone_modes)",
    demo: "fullscreen",
    query: { fixture: "microphone_modes" },
    t: 4500,
    mockup: FULL_SCREEN,
    tickets: ["JAR-510", "JAR-572"],
  },
  {
    // The voice column: waking on the name goes off and on, then
    // the voice is cut and given back, each from the core's events.
    name: "settings-voice",
    title: "Réglages · Voix : réveil coupé, voix coupée (?demo=settings_voice)",
    demo: "settings_voice",
    t: 3000,
    animation: { fromMs: 0, durationMs: 6000, fps: 15 },
    tickets: ["JAR-151"],
  },
  {
    name: "settings-missing",
    title: "Réglages · Fonctions quand le cœur ne les liste pas (?demo=settings_missing)",
    demo: "settings_missing",
    t: 0,
    mockup: { board: "03-reglages.png", x: 0, y: 0, width: 1223, height: 764 },
    tickets: ["JAR-150", "JAR-154"],
  },
  {
    name: "settings-listening",
    title: "Réglages · Écoute et mémoire (?demo=settings_listening), face à la planche Réglages",
    demo: "settings_listening",
    t: 0,
    mockup: { board: "03-reglages.png", x: 0, y: 1552, width: 1223, height: 764 },
    tickets: ["JAR-152", "JAR-153"],
  },
  {
    name: "settings-memory-edit",
    title: "Réglages · Mémoire, un souvenir en cours de correction (?demo=settings_memory_edit)",
    demo: "settings_memory_edit",
    t: 0,
    tickets: ["JAR-548"],
  },
  {
    // The update of 0.2.0: `update.state` checks, carries the bytes, then
    // makes it ready with its size and notes.
    name: "settings-updates",
    title: "Réglages · Mises à jour, 0.2.0 téléchargée et prête (?demo=settings_updates), face à la planche Mises à jour",
    demo: "settings_updates",
    t: 5000,
    mockup: { board: "04-premier-lancement-historique-mises-a-jour.png", x: 0, y: 1552, width: 1223, height: 764 },
    tickets: ["JAR-159"],
  },
  {
    name: "settings-updates-check",
    title: "Réglages · Mises à jour, de la recherche à « Redémarrer et installer » (?demo=settings_updates)",
    demo: "settings_updates",
    t: 0,
    animation: { fromMs: 0, durationMs: 5000, fps: 15 },
    tickets: ["JAR-159"],
  },
  {
    // The shell under Wayland: each shortcut `unavailable`.
    name: "settings-listening-wayland",
    title: "Réglages · Écoute, raccourcis indisponibles sous Wayland (?demo=settings_listening_wayland)",
    demo: "settings_listening_wayland",
    t: 0,
    tickets: ["JAR-152"],
  },
  {
    name: "settings-privacy",
    title: "Réglages · Confidentialité (?demo=settings_privacy), sans maquette : face à « Écoute et mémoire »",
    demo: "settings_privacy",
    t: 0,
    mockup: { board: "03-reglages.png", x: 0, y: 1552, width: 1223, height: 764 },
    tickets: ["JAR-155", "JAR-442", "JAR-522"],
  },
  {
    name: "settings-functions",
    title: "Réglages · Fonctions, la liste des plugins et la fiche du premier (?demo=settings_theme_functions)",
    demo: "settings_theme_functions",
    t: 0,
    tickets: ["JAR-154", "JAR-351", "JAR-372"],
  },
  ...[
    ["", "le champ et les services connus", "JAR-580"],
    ["_rights", "les droits d'un service connu", "JAR-580"],
    ["_address", "les droits d'une adresse collée", "JAR-580"],
    ["_waiting", "l'attente du navigateur", "JAR-580"],
    ["_ready", "« C'est prêt » et son exemple", "JAR-581"],
    ["_searching", "la recherche d'un service en cours", "JAR-582"],
    ["_found", "le serveur officiel trouvé", "JAR-582"],
    ["_unofficial", "le serveur non officiel et son avertissement", "JAR-582"],
    ["_servers", "plusieurs serveurs au choix", "JAR-582"],
    ["_none", "le service introuvable", "JAR-582"],
    ["_unreachable", "le service injoignable", "JAR-582"],
    ["_program", "le formulaire d'un programme installé", "JAR-766"],
    ["_program_missing", "le programme introuvable", "JAR-766"],
  ].flatMap(([screen, what, ticket]) =>
    ["", "_light"].map((theme) => ({
      name: `settings-connection${screen}${theme}`.replaceAll("_", "-"),
      title: `Ajouter une connexion : ${what}${theme === "" ? "" : ", thème clair"} (?demo=settings_connection${screen}${theme})`,
      demo: `settings_connection${screen}${theme}`,
      t: 2000,
      tickets: [ticket],
    })),
  ),
  {
    name: "settings-general",
    title: "Réglages · Général, le thème, la barre des fonctions, le démarrage et « Relancer l'accueil » (?demo=settings_theme)",
    demo: "settings_theme",
    t: 0,
    tickets: ["JAR-154", "JAR-269", "JAR-351", "JAR-368"],
  },
  // The settings while Jarvis asks for approval, sends a notice and answers:
  // the waiting layer over the screen, in both themes.
  {
    name: "settings-waiting",
    title: "Réglages : carte d'accord, message et réponse en attente (?demo=settings_waiting)",
    demo: "settings_waiting",
    t: 500,
    tickets: ["JAR-624"],
  },
  {
    name: "settings-waiting-light",
    title: "Réglages en thème clair : carte d'accord, message et réponse en attente (?demo=settings_waiting&theme=light)",
    demo: "settings_waiting",
    query: { theme: "light" },
    t: 500,
    tickets: ["JAR-624"],
  },
  ...[
    ["", "plein écran sur l'écran principal"],
    ["_borderless", "plein écran fenêtré, second écran, 1920 × 1080"],
    ["_windowed", "fenêtré, 1600 × 900"],
    ["_unplugged", "l'écran choisi débranché"],
    ["_unread", "les écrans illisibles, le mode seul"],
  ].flatMap(([kind, what]) =>
    // The `theme_switch` stream turns the light theme on at 1 s.
    [
      { name: "settings-display", theme: "", t: 0 },
      { name: "settings-light-display", theme: " en thème clair", t: 2000 },
    ].map(({ name, theme, t }) => ({
      name: `${name}${kind.replace("_", "-")}`,
      title: `Réglages${theme} · Affichage, ${what} (?demo=settings_display${kind})`,
      demo: `settings_display${kind}`,
      t,
      tickets: ["JAR-521"],
    })),
  ),
  {
    // « Relancer l'accueil » sits below the other rows: the demo scrolls to
    // it, as the bench captures no scrolling.
    name: "settings-restart",
    title: "Réglages · Général : « Relancer l'accueil » (?demo=settings_restart)",
    demo: "settings_restart",
    t: 500,
    tickets: ["JAR-269"],
  },
  {
    name: "settings-light-restart",
    title: "Réglages · Général en thème clair : « Relancer l'accueil » (?demo=settings_restart)",
    demo: "settings_restart",
    t: 2000,
    tickets: ["JAR-269"],
  },
  {
    // `theme.changed` turns the light theme on at 1 s and off at 4 s: the
    // whole window changes its colors, the switch follows.
    name: "settings-theme",
    title: "Réglages · Thème clair allumé puis éteint (?demo=settings_theme)",
    demo: "settings_theme",
    t: 2000,
    animation: { fromMs: 500, durationMs: 4000, fps: 15 },
    tickets: ["JAR-154"],
  },
  ...["functions", "general", "model", "listening", "updates", "privacy"].map((section) => ({
    name: `settings-light-${section}`,
    title: `Réglages en thème clair · ${section} (?demo=settings_theme_${section})`,
    demo: `settings_theme_${section}`,
    t: 2000,
    tickets: section === "general" ? ["JAR-154", "JAR-269"] : section === "functions" ? ["JAR-154", "JAR-351", "JAR-372"] : ["JAR-154"],
  })),
  {
    // The demo's day is 7 December 2026 in Paris (`mock::history`): the
    // bench captures in that time zone, so today and yesterday hold.
    name: "history",
    title: "Historique (?demo=history), face à la planche du milieu",
    demo: "history",
    t: 0,
    mockup: { board: "04-premier-lancement-historique-mises-a-jour.png", x: 0, y: 776, width: 1223, height: 764 },
    tickets: ["JAR-156"],
  },
  {
    // The list scrolls down and loads the older pages, then « build » is typed.
    name: "history-scroll-search",
    title: "Historique : défilement puis recherche (?demo=history)",
    demo: "history",
    t: 4500,
    animation: { fromMs: 0, durationMs: 5000, fps: 15 },
    tickets: ["JAR-156"],
  },
  {
    name: "history-empty",
    title: "Historique vide (?demo=history_empty)",
    demo: "history_empty",
    t: 0,
    tickets: ["JAR-156"],
  },
  {
    // The bar of functions on the left and the reminders' window opened
    // beside its icon, its page served by `npm run dev` as the shell serves it.
    name: "function-window",
    title: "Barre des fonctions à gauche, fenêtre des rappels (?demo=function_window)",
    demo: "function_window",
    t: 0,
    tickets: ["JAR-362", "JAR-368"],
  },
  {
    name: "function-window-light",
    title: "Barre des fonctions et fenêtre en thème clair (?demo=function_window_light)",
    demo: "function_window_light",
    t: 0,
    tickets: ["JAR-362", "JAR-368"],
  },
  {
    name: "function-window-top",
    title: "Barre des fonctions en haut (?demo=function_window_top)",
    demo: "function_window_top",
    t: 0,
    tickets: ["JAR-368"],
  },
  {
    name: "function-window-right",
    title: "Barre des fonctions à droite (?demo=function_window_right)",
    demo: "function_window_right",
    t: 0,
    tickets: ["JAR-368"],
  },
  {
    // The mail templates' window opened beside its icon.
    name: "mail-templates-window",
    title: "Fenêtre des modèles de mails (?demo=mail_templates_window)",
    demo: "mail_templates_window",
    t: 0,
    tickets: ["JAR-439"],
  },
  {
    name: "mail-templates-window-light",
    title: "Fenêtre des modèles de mails en thème clair (?demo=mail_templates_window_light)",
    demo: "mail_templates_window_light",
    t: 0,
    tickets: ["JAR-439"],
  },
  {
    // The files' window: the plugin's journal of its last changes, and the
    // way to the folders' settings.
    name: "files-window",
    title: "Fenêtre des fichiers, derniers changements (?demo=files_window)",
    demo: "files_window",
    t: 0,
    tickets: ["JAR-439"],
  },
  {
    name: "files-window-light",
    title: "Fenêtre des fichiers en thème clair (?demo=files_window_light)",
    demo: "files_window_light",
    t: 0,
    tickets: ["JAR-439"],
  },
  {
    // The notes' window: a note to add, the search, the notes.
    name: "notes-window",
    title: "Fenêtre des notes (?demo=notes_window)",
    demo: "notes_window",
    t: 0,
    tickets: ["JAR-577"],
  },
  {
    name: "notes-window-light",
    title: "Fenêtre des notes en thème clair (?demo=notes_window_light)",
    demo: "notes_window_light",
    t: 0,
    tickets: ["JAR-577"],
  },
  {
    // The revision cards' window: today's cards, the decks, a card to add.
    name: "function-window-study",
    title: "Fenêtre des révisions (?demo=function_window_study)",
    demo: "function_window_study",
    t: 0,
    tickets: ["JAR-439"],
  },
  {
    name: "function-window-study-light",
    title: "Fenêtre des révisions en thème clair (?demo=function_window_study_light)",
    demo: "function_window_study_light",
    t: 0,
    tickets: ["JAR-439"],
  },
  {
    name: "history-unavailable",
    title: "Historique illisible (?demo=history_unavailable)",
    demo: "history_unavailable",
    t: 0,
    tickets: ["JAR-156"],
  },
  {
    // The board's state: a step waits for « oui », pages were read.
    name: "fullscreen-panels",
    title: "Plein écran : Sources et Activité reliés au noyau, une étape attend l'accord",
    demo: "activity_turn",
    t: 3000,
    mockup: FULL_SCREEN,
    tickets: ["JAR-144"],
  },
  {
    name: "fullscreen-activity",
    title: "Plein écran : Activité seule (aucune source)",
    demo: "tool_turn",
    t: 3000,
    mockup: FULL_SCREEN,
    tickets: ["JAR-144"],
  },
  {
    name: "fullscreen-no-panel",
    title: "Plein écran sans panneau",
    demo: "rest",
    t: 3000,
    mockup: FULL_SCREEN,
    tickets: ["JAR-144"],
  },
  {
    // The entry, once: the core, then the links, then the panels.
    name: "fullscreen-entry",
    title: "Plein écran : entrée orchestrée",
    demo: "activity_turn",
    t: 2200,
    animation: { fromMs: 0, durationMs: 2800, fps: 20 },
    tickets: ["JAR-144"],
  },
  {
    // A step waits for « oui » in amber, is allowed, runs, then ends.
    name: "activity-approval",
    title: "Activité : une étape attend l'accord, puis s'exécute",
    demo: "activity_turn",
    t: 3000,
    animation: { fromMs: 2500, durationMs: 5000, fps: 15 },
    tickets: ["JAR-144"],
  },
  {
    // The panel slides in with its first step; the second read of a file
    // opens the tool's box, which grows with each call.
    name: "activity-box",
    title: "Activité : deux lectures de fichier dans une même boîte, qui grandit",
    demo: "activity_turn",
    t: 1500,
    animation: { fromMs: 500, durationMs: 2000, fps: 20 },
    tickets: ["JAR-386"],
  },
  {
    // « Reprendre la conversation » pressed at 1.2 s: the full screen follows.
    name: "history-resume",
    title: "Historique : reprendre la conversation (?demo=history_resume)",
    demo: "history_resume",
    t: 2500,
    animation: { fromMs: 0, durationMs: 2500, fps: 15 },
    tickets: ["JAR-157"],
  },
  {
    // « Supprimer » at 0.8 s asks again; confirmed at 2.2 s, the next one opens.
    name: "history-delete-confirm",
    title: "Historique : suppression à confirmer (?demo=history_delete)",
    demo: "history_delete",
    t: 1500,
    mockup: { board: "04-premier-lancement-historique-mises-a-jour.png", x: 0, y: 776, width: 1223, height: 764 },
    tickets: ["JAR-157"],
  },
  {
    name: "history-delete",
    title: "Historique : supprimer une conversation (?demo=history_delete)",
    demo: "history_delete",
    t: 3500,
    animation: { fromMs: 0, durationMs: 3500, fps: 15 },
    tickets: ["JAR-157"],
  },
  // The start with the computer, with no mockup of its own: the
  // question of the first launch, answered « Oui » at 1.6 s, and the switch
  // of « Général », turned on at 1.6 s.
  {
    name: "autostart-question",
    title: "Premier lancement : lancer au démarrage ? (?demo=autostart_question)",
    demo: "autostart_question",
    t: 800,
    mockup: FULL_SCREEN,
    animation: { fromMs: 0, durationMs: 2500, fps: 15 },
    tickets: ["JAR-189"],
  },
  {
    name: "autostart-setting",
    title: "Réglages · Général : « Lancer au démarrage » (?demo=autostart_setting)",
    demo: "autostart_setting",
    t: 2500,
    mockup: { board: "03-reglages.png", x: 0, y: 0, width: 1223, height: 764 },
    animation: { fromMs: 0, durationMs: 2500, fps: 15 },
    tickets: ["JAR-189"],
  },
];
