// Every text the HUD shows, in one module: French for now, as the mockups;
// English comes later by swapping this module (HUD rules, § 2).

import type { SessionFailure } from "./history/session.svelte";
import type { SettingsSection } from "./nav/screen";
import type { OrbState } from "./orb/state";
import type { ShortcutAction } from "./protocol/ShortcutAction";
import type { NoticeLevel } from "./protocol/NoticeLevel";
import type { OnboardingStep } from "./protocol/OnboardingStep";
import type { BubbleKey } from "./reduced/bubble";
import type { PluginPermission } from "./protocol/PluginPermission";
import type { ProfileKind } from "./protocol/ProfileKind";
import type { ShortcutState } from "./protocol/ShortcutState";
import type { Decision } from "./protocol/Decision";
import type { ValidationMode } from "./protocol/ValidationMode";
import type { DiffLineKind } from "./popups/file/change";
import type { LookMode } from "./popups/screen/look";
import type { PrivacyNote } from "./protocol/PrivacyNote";

/** A command the core never received (the bridge is down). */
const UNREACHABLE = "Jarvis ne répond pas : rien n'a changé.";

/** Small counts said in words (« Il manque deux informations »), from 0. */
const numberWords = ["zéro", "une", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix"];

/** The states a status badge names. */
export type BadgeState = "active" | "ready" | "waiting" | "working" | "error";

/** How an action of a past turn ended (`history/turns.ts`). */
export type ActionOutcome = "done" | "agreed" | "refused" | "notDone" | "pending";

/** How a past turn ended, when it did not end with its whole answer. */
export type TurnEnd = "interrupted" | "failed" | "running";

/** The locale dates and times are written in (`Intl`). */
export const LOCALE = "fr-FR";

/**
 * What left the computer, one sentence per closed `PrivacyNote` of the
 * protocol (JAR-169, ADR-0067). A plugin picks the note; the HUD owns the
 * words, so no plugin can say « nothing left » itself.
 */
const PRIVACY = {
  analyzed_locally_not_saved: "Image analysée sur cet ordinateur, non enregistrée.",
  only_query_sent:
    "Seule la recherche est sortie de cet ordinateur, vers le service de recherche. La réponse a été écrite en local.",
  nothing_sent: "Rien n'est sorti de cet ordinateur.",
  kept_undoable: "La modification reste annulable un moment, et une copie de l'ancienne version est gardée.",
} satisfies Record<PrivacyNote, string>;

export const texts = {
  badge: {
    active: "Actif",
    ready: "Prêt",
    waiting: "En attente",
    working: "En cours",
    error: "Erreur",
  } satisfies Record<BadgeState, string>,
  progress: {
    /** Read by a screen reader when the progress has no known end. */
    indeterminate: "En cours",
  },
  brand: {
    name: "JARVIS",
  },
  /** The model's state in the full screen's header (JAR-145). */
  modelState: {
    starting: "Le modèle démarre",
    downloading: "Téléchargement du modèle",
    stopped: "Modèle arrêté",
    degraded: "Le modèle répond mal",
    down: "Le modèle est en panne",
  },
  telemetry: {
    /** The footer's telemetry, read by a screen reader as one group. */
    label: "Télémétrie",
    cpu: "CPU",
    gpu: "GPU",
    speed: "Débit",
    units: { gigabytes: "Go", tokensPerSecond: "tk/s", percent: "%" },
  },
  bridge: {
    /** Shown when the core's event feed does not open, before its reason. */
    feedFailed: "Le flux d'événements du cœur ne s'ouvre pas :",
  },
  nav: {
    /** The way back to the full screen, from every other screen. */
    back: "Revenir à Jarvis",
    settings: "Réglages",
    history: "Historique",
    /** The full screen's help: the keys, behind a small corner button (JAR-221). */
    help: "Aide",
    /** The reduced window's button, read by a screen reader. */
    openFullscreen: "Ouvrir le plein écran",
    /** Shown when the window could not be switched. */
    switchFailed: "La fenêtre n'a pas pu changer.",
  },
  approval: {
    /** The card's kicker (mockup 02). */
    waiting: "Jarvis attend ta réponse",
    run: "Lancer",
    no: "Non",
    /** « Toujours », for the precise value shown (ADR-0010). */
    alwaysValue: "Toujours pour cette valeur",
    /** « Toujours », for a tool asked only by the validation mode. */
    alwaysTool: "Toujours pour cet outil",
    /** Before the folder a call acts in. */
    folder: "Dans",
    /** ADR-0030's warning; the sources follow. */
    untrusted: (sources: string) =>
      `Cette étape suit la lecture de ${sources} : vérifie que c'est bien toi qui la demandes.`,
    voiceBoth: "Tu peux aussi répondre « oui » ou « non » à voix haute.",
    voiceNo: "Tu peux aussi répondre « non » à voix haute ; « oui » se donne ici.",
    keysRun: "Entrée pour lancer, Échap pour refuser",
    keysNo: "Échap pour refuser",
    /** Shown when the core did not take the answer; its reason follows. */
    refused: "La réponse n'a pas été prise :",
    /** Shown when the answer could not reach the core. */
    unsent: "La réponse n'a pas pu être envoyée.",
  },
  answer: {
    /** The answer's scrolling region, read by a screen reader. */
    region: "Réponse de Jarvis",
    /** The request's scrolling region, read by a screen reader. */
    request: "Ta demande",
    /** A turn stopped before its end (`turn.ended` interrupted). */
    interrupted: "Réponse arrêtée.",
    /** A turn that failed without saying why. */
    failed: "La réponse a échoué.",
  },
  entry: {
    /** The button that opens the field. */
    open: "Écrire",
    /** The field's name, read by a screen reader. */
    label: "Écrire à Jarvis",
    placeholder: "Écris ta demande, Entrée pour l'envoyer",
    send: "Envoyer",
    /** Sends `turn.interrupt` for the running turn. */
    stop: "Arrêter",
    /** The core could not be reached. */
    unreachable: "Jarvis ne répond pas : la demande n'est pas partie.",
    modelUnavailable: "Le modèle n'est pas prêt : réessaie dans un instant.",
    /** Another refusal of `turn.submit` or `turn.interrupt`. */
    refused: "Jarvis n'a pas pu prendre la demande.",
  },
  keys: {
    /** The full screen's help panel, above its keys (JAR-228). */
    title: "Raccourcis",
    /** Held in the window to speak (JAR-168). */
    ptt: { keys: ["Espace"], action: "Parler, touche maintenue" },
    /** Typing a letter opens the field (window key, always there). */
    type: { keys: ["A…Z"], action: "Écrire une demande" },
    /** Escape reduces the window to the orb (the tray's « Mode orbe »). */
    reduce: { keys: ["Échap"], action: "Passer en mode orbe" },
    /** What each global shortcut does, beside its keys. */
    actions: {
      wake: "M'appeler",
      pause: "Me mettre en pause",
      stop: "M'arrêter",
    } satisfies Record<ShortcutAction, string>,
    /** The Super key (Tauri's `Super`, `Meta`, `Command`), as each system names it. */
    superKey: { windows: "Win", macos: "Cmd", linux: "Super" },
    /** Key names as the user's keyboard shows them. */
    names: {
      Control: "Ctrl",
      Shift: "Maj",
      Space: "Espace",
    } as Record<string, string>,
  },
  autostart: {
    title: "Lancer au démarrage",
    help: "Jarvis démarre avec l'ordinateur et attend dans la zone de notification, sans ouvrir de fenêtre.",
    /** The first launch's question. */
    question: "Lancer Jarvis au démarrage ?",
    questionHelp:
      "Il attendra dans la zone de notification, sans ouvrir de fenêtre. Tu pourras changer d'avis dans Réglages, Fonctions.",
    yes: "Oui, au démarrage",
    no: "Non merci",
    accepted: "Jarvis se lancera au démarrage de l'ordinateur.",
    declined: "Jarvis ne se lancera pas au démarrage.",
    /** A development build, or no core. */
    unavailable: "Cette version de Jarvis ne peut pas se lancer au démarrage.",
    loadFailed: "Le démarrage automatique n'a pas pu être lu.",
    changeFailed: "Le système a refusé le changement.",
    /** The system answers with the position it had. */
    kept: "Le système a gardé l'ancien réglage.",
    unreachable: "Jarvis ne répond pas : rien n'a changé.",
    retry: "Réessayer",
  },
  screens: {
    /** A screen whose content comes with a later ticket. */
    notYet: "Cet écran n'est pas encore disponible.",
  },
  onboarding: {
    /** The first launch's heading and lead (mockup 04, top board). */
    title: "Jarvis s'installe",
    lead: "Il télécharge une seule fois ce qu'il faut pour comprendre, réfléchir et parler sur cet ordinateur. Ensuite, il fonctionne sans connexion.",
    /** The progress bar's accessible name. */
    download: "Téléchargement des modèles",
    /** « 8,1 Go sur 13,4 Go »; each size already carries its unit. */
    size: (done: string, total: string) => `${done} sur ${total}`,
    /**
     * The core's time left, in words: « environ 3 minutes ». Rounded to the
     * minute past one, so a short wait reads as one; the core omits it until
     * its speed is measured.
     */
    remaining: (ms: number) => {
      if (ms < 60_000) {
        const seconds = Math.max(1, Math.round(ms / 1_000));
        return `environ ${seconds} seconde${seconds > 1 ? "s" : ""}`;
      }
      if (ms < 3_600_000) {
        const minutes = Math.max(1, Math.round(ms / 60_000));
        return `environ ${minutes} minute${minutes > 1 ? "s" : ""}`;
      }
      const hours = Math.floor(ms / 3_600_000);
      const minutes = Math.round((ms % 3_600_000) / 60_000);
      return minutes === 0 ? `environ ${hours} h` : `environ ${hours} h ${minutes}`;
    },
    /** Before the core has listed what is installed. */
    checking: "Lecture des modèles…",
    /** The whole run ended. */
    done: "Terminé",
    paused: "Téléchargement en pause",
    /** Stops the download at the byte reached (`models.pause`). */
    pause: "Mettre en pause",
    resume: "Reprendre",
    retry: "Réessayer",
    /** A failed row's retry, read by a screen reader: the visible word stays « Réessayer ». */
    retryOf: (label: string) => `Réessayer le téléchargement de ${label}`,
    /** The state line when a run ended with a failed model. */
    stopped: "Le téléchargement s'est arrêté.",
    /** The first launch's way out, once every model is ready. */
    continue: "Continuer",
    light: "Installer plutôt le modèle léger",
    /** A command the core never received (the bridge is down). */
    unreachable: UNREACHABLE,
    /** The models folder could not be read (a `failed` installation). */
    installFailed: (reason: string) => `L'installation n'a pas pu être lue : ${reason}`,
    /** One model's download failed. */
    itemFailed: (reason: string) => `Échec du téléchargement : ${reason}`,
    /** A pause, a resume or a retry the core refused. */
    commandRefused: (code: string) => `Jarvis n'a pas pu changer le téléchargement (${code}).`,
    parts: {
      language: "Modèle de langage",
      vision: "Partie vision du modèle (même Qwen3 8)",
      listening: "Écoute et reconnaissance vocale",
      voice: "Voix",
      voiceFr: "Voix française",
      voiceEn: "Voix anglaise",
    },
  },
  /**
   * The first-launch journey's frame (JAR-263, ADR-0072): the seven steps'
   * names, one plain sentence each, and the way through. The core sends the
   * list and the current step; these are the words it is shown with.
   */
  journey: {
    /** The rail's accessible name. */
    rail: "Étapes de l'accueil",
    steps: {
      welcome: "Bienvenue",
      machine: "La machine",
      model: "Le modèle",
      voice: "Langue et voix",
      microphone: "Le micro",
      download: "Le téléchargement",
      ready: "Prêt",
    } satisfies Record<OnboardingStep, string>,
    /** What each step settles, in the second person, as the rest of the HUD. */
    leads: {
      welcome: "Nous allons préparer Jarvis ensemble, en quelques étapes. Rien n'est choisi à ta place.",
      machine: "Jarvis regarde la carte graphique de ton ordinateur et sa mémoire vidéo, pour proposer un modèle qui tourne bien.",
      model: "Choisis le modèle de langage qui répondra, selon ce que ta machine peut faire.",
      voice: "Choisis la langue de Jarvis et écoute sa voix avant de continuer.",
      microphone: "Choisis ton micro et dis « Jarvis » une fois. Tu peux passer cette étape.",
      download: "Jarvis installe le modèle choisi. Tu peux fermer Jarvis : il reprendra où il s'est arrêté.",
      ready: "Tout est en place. Dis « Jarvis » pour lui parler, ou écris-lui.",
    } satisfies Record<OnboardingStep, string>,
    /** The welcome step: what Jarvis does, and what stays on this computer (JAR-264). */
    welcome: {
      what: "Jarvis écoute ta voix, comprend ta demande et répond, à l'écrit comme à l'oral, avec un modèle qui tourne sur cet ordinateur. Il peut aussi agir sur ton ordinateur, avec ton accord.",
      privacy:
        "Tout ce que tu dis, tes conversations et ce que Jarvis retient restent ici. Seules la recherche web, la mise à jour, le mail et l'agenda passent par internet, quand tu les utilises.",
    },
    /** The machine step, drawn from `OnboardingState.machine`, never guessed (JAR-264). */
    machine: {
      reading: "Lecture de ta machine…",
      /** A value the driver did not give: shown, never replaced by a zero. */
      unknown: "Non communiqué",
      facts: {
        card: "Carte graphique",
        memory: "Mémoire vidéo",
        driver: "Pilote",
      },
      advice: {
        noCard:
          "Aucune carte NVIDIA détectée : Jarvis tournera sur le processeur, plus lentement. Pour en profiter pleinement, installe une carte NVIDIA, puis relance Jarvis.",
        belowSmallest:
          "La mémoire vidéo de ta carte est sous le plus petit modèle : il tournera en partie sur le processeur, plus lentement. Tu peux continuer ainsi, ou utiliser une carte avec plus de mémoire.",
        driverTooOld: (minimum: number) =>
          `Ton pilote NVIDIA est trop ancien : la version ${minimum} ou plus récente est nécessaire. Mets-le à jour, puis relance Jarvis.`,
      },
    },
    /** What a screen reader hears when the step changes. */
    announce: (position: number, total: number, title: string) => `Étape ${position} sur ${total} : ${title}`,
    previous: "Précédent",
    next: "Suivant",
    /**
     * The microphone step may be passed (ADR-0072 point 2): its primary
     * button says so until Jarvis heard its name (JAR-267).
     */
    pass: "Passer",
    /** The last step ends the journey (`onboarding.finish`). */
    finish: "Terminer",
    /**
     * A move the core refused. Its reason is the core's English; the HUD says
     * what the user can act on, and names the step asked for.
     */
    refused: (step: string) => `Impossible d'aller à « ${step} » pour le moment.`,
    /** A command the core never received (the bridge is down). */
    unreachable: UNREACHABLE,
    /** The preselected profile could not be written when the model step was left. */
    profileRefused: "Jarvis n'a pas pu enregistrer le modèle présélectionné.",
    /** The discreet line the frame carries during the steps after the choice. */
    download: {
      /** The progress bar's accessible name. */
      label: "Téléchargement du modèle de langage",
      /** The line's visible name. */
      name: "Modèle de langage",
      /** The figure's words, by the state of the download. */
      ready: "Prêt",
      paused: "En pause",
      failed: "Interrompu",
      waiting: "En attente",
      running: "En cours",
      /** « 7,4 Go sur 11,6 Go »; each size already carries its unit. */
      size: (done: string, total: string) => `${done} sur ${total}`,
    },
    /** The microphone and wake-word step (JAR-267). */
    microphone: {
      /** The microphone list's label. */
      choose: "Ton micro",
      /** The level meter's visible and accessible name. */
      level: "Niveau du micro",
      /** The step waits for one « Jarvis ». */
      waiting: "Dis « Jarvis » une fois, pour vérifier que le réveil marche.",
      /** The wake word was heard. */
      heard: "Jarvis t'a entendu.",
      /** Nothing was heard within the step's wait (JAR-267's 8 s). */
      timeout:
        "Toujours rien entendu. Vérifie que le micro choisi est le bon, puis réessaie. Tu peux aussi passer cette étape.",
      retry: "Réessayer",
      /** `audio.devices` listed nothing. */
      noMicrophone: "Aucun micro trouvé. Branche un micro, puis réessaie.",
      /** `audio.devices` was refused or did not answer. */
      devicesFailed: "Les micros n'ont pas pu être lus.",
      /** The settings, where the chosen microphone is kept, could not be read. */
      settingsFailed: "Le micro choisi n'a pas pu être lu.",
      loading: "Lecture du micro…",
    },
  },
  popups: {
    /** The frame's close button, read by a screen reader (the glyph is ×). */
    close: "Fermer",
    /** The privacy line, by the note the plugin picked. */
    privacy: PRIVACY,
    /** Shown on a popup whose command the core refused, with its code. */
    refused: (code: string) => `Jarvis n'a pas pu le faire (${code}).`,
    web: {
      /** The heading: « Jarvis a trouvé quatre sources ». */
      found: (count: number) =>
        count === 0
          ? "Jarvis n'a trouvé aucune source"
          : `Jarvis a trouvé ${count === 1 ? "une source" : `${frenchNumber(count)} sources`}`,
      sources: "Sources",
      /** Under « Sources »: what was sent to the search service. */
      query: (query: string) => `Recherche : ${query}`,
      /** In place of the site, for a page the answer does not rest on. */
      notOpened: "Trouvé, pas ouvert",
      /** A citation's name for a screen reader: « Source 1 : Brave Search API… ». */
      cite: (number: number, title: string) => `Source ${number} : ${title}`,
      /** A source whose address is not a web page: shown, not linked. */
      noLink: "adresse non ouvrable",
      /** The answer cites a source the list does not have. */
      unknownCite: (number: number) => `Source ${number} introuvable`,
      /** JAR-169's `only_query_sent`. */
      privacy: PRIVACY.only_query_sent,
    },
    /** « Regarder l'écran » (`PopupEcran`, JAR-162). */
    screen: {
      /** The card's heading before the plugin sends the question. */
      title: "Regard sur l'écran",
      /** The toolbar, read by a screen reader. */
      toolbar: "Zone à regarder",
      modes: {
        zone: "Zone",
        window: "Fenêtre",
        screen: "Écran entier",
      } satisfies Record<LookMode, string>,
      look: "Regarder",
      /** The look button while Jarvis looks. */
      looking: "Jarvis regarde…",
      /** The selection, read by a screen reader while Jarvis looks. */
      lookingArea: "Jarvis regarde la zone choisie.",
      privacy: PRIVACY.analyzed_locally_not_saved,
      save: "Enregistrer l'image",
      lookElsewhere: "Regarder ailleurs",
    },
    /** « Fichier modifié » (`PopupFichier`, JAR-162). */
    file: {
      title: (file: string) => `Jarvis a modifié ${file}`,
      /** Where and when: « Dans ~/projets/api, il y a quelques secondes ». */
      subtitle: (folder: string, since: string) => `Dans ${folder}, ${since}`,
      since: {
        seconds: "il y a quelques secondes",
        minute: "il y a une minute",
        minutes: (n: number) => `il y a ${n} minutes`,
        hour: "il y a une heure",
        hours: (n: number) => `il y a ${n} heures`,
      },
      /** The diff, read by a screen reader. */
      diff: "Lignes modifiées",
      /** Each line's kind, read by a screen reader (the colors and the sign show it). */
      kinds: {
        kept: "inchangée",
        removed: "retirée",
        added: "ajoutée",
      } satisfies Record<DiffLineKind, string>,
      line: (n: number) => `ligne ${n}`,
      undo: "Annuler la modification",
      undoing: "Annulation…",
      undone: (file: string) => `Modification annulée : ${file} a retrouvé sa version d'avant.`,
      open: "Ouvrir le fichier",
      privacy: PRIVACY.kept_undoable,
    },
    /** The e-mail template surface (JAR-163). */
    mail: {
      title: "Modèles d'e-mails",
      list: "Modèles",
      newTemplate: "Nouveau modèle",
      preview: "Aperçu",
      to: "À",
      subject: "Objet",
      /** The right column's heading: how much the template still lacks. */
      missing: (count: number) =>
        count === 0
          ? "Tout est complété"
          : count === 1
            ? "Il manque une information"
            : `Il manque ${count < numberWords.length ? numberWords[count] : count} informations`,
      dictate: "Tu peux aussi les dicter.",
      nothingSent: "Jarvis n'envoie rien : le message s'ouvre dans ta messagerie.",
      open: "Ouvrir dans la messagerie",
      copy: "Copier le texte",
      copied: "Texte copié.",
      copyFailed: "Le texte n'a pas pu être copié.",
      /** Said under the buttons when the core cannot open the mail application yet. */
      openUnavailable: "L'ouverture dans la messagerie n'est pas encore reliée.",
    },
    /** The Office surfaces (JAR-163). */
    office: {
      eyebrow: "Documents Office",
      changes: (count: number, document: string) =>
        `${count} modification${count > 1 ? "s" : ""} dans ${document}`,
      tracked: "En suivi des modifications. Mise en forme d'origine conservée.",
      list: "Modifications",
      acceptAll: "Accepter tout",
      showIn: (app: string) => `Voir dans ${app}`,
      /** A button whose surface does not name its application. */
      open: "Ouvrir dans Office",
      cancel: "Annuler",
      /** Said under the buttons when the core cannot act on the document yet. */
      actionsUnavailable: "Ces actions ne sont pas encore reliées au document.",
      rendered: "Vérifié par rendu",
      slideAdded: (slide: number, document: string) => `Diapositive ${slide} ajoutée à ${document}`,
    },
  },
  /** The reduced window's status bubble (JAR-148): what Jarvis is doing. */
  bubble: {
    listening: "Je t'écoute",
    working: "Je m'en occupe",
    paused: "En pause",
    modelDownloading: "Je télécharge le modèle",
    modelStarting: "Le modèle démarre",
    modelDegraded: "Le modèle répond mal",
    modelDown: "Le modèle est en panne",
  } satisfies Record<BubbleKey, string>,
  /** The core's notices, by the orb and on the full screen (JAR-148). */
  notices: {
    /** The live region's name, read by a screen reader. */
    region: "Notices de Jarvis",
    /** Each level's word, so it is not told by its color alone. */
    level: {
      info: "Info",
      success: "Fait",
      warning: "Attention",
      error: "Erreur",
    } satisfies Record<NoticeLevel, string>,
    /** The close button, read with the notice's text. */
    dismiss: "Fermer",
    /** Shown on a notice whose command the core refused, with its code. */
    refused: (code: string) => `Jarvis n'a pas pu le faire (${code}).`,
    /** The folded oldest notice's button, to read it whole. */
    unfold: "Déplier",
    /** Notices past the ones shown: « 2 autres notices ». */
    more: (count: number) => (count === 1 ? "1 autre notice" : `${count} autres notices`),
  },
  history: {
    search: "Chercher",
    searchPlaceholder: "Chercher dans l'historique",
    /** What the search covers: `history.list`'s preview, nothing more. */
    searchScope: "Cherche dans le début de la première demande de chaque conversation.",
    today: "Aujourd'hui",
    yesterday: "Hier",
    /** A day of the month as French writes it: « 1er », then « 2 ». */
    dayOfMonth: (day: string) => (day === "1" ? "1er" : day),
    /** A time of day, from `Intl`'s hour and minute: « 9 h 42 ». */
    time: (hour: string, minute: string) => `${hour} h ${minute}`,
    /** When a conversation happened: « Aujourd'hui à 9 h 42 ». */
    when: (day: string, time: string) => `${day} à ${time}`,
    /** The model of a profile marked local. */
    localModel: "modèle sur cet ordinateur",
    /** The model of a profile Jarvis no longer has, or could not read. */
    namedModel: (name: string) => `modèle « ${name} »`,
    loading: "Chargement de l'historique…",
    loadingMore: "Chargement des conversations plus anciennes…",
    empty: "Aucune conversation pour l'instant. Elles s'afficheront ici après ta première demande.",
    noMatch: (query: string) => `Aucune première demande ne contient « ${query} ».`,
    unavailable: "L'historique ne peut pas être lu pour l'instant.",
    failed: "L'historique n'a pas pu être chargé.",
    moreFailed: "Les conversations plus anciennes n'ont pas pu être chargées.",
    retry: "Réessayer",
    sessionLoading: "Chargement de la conversation…",
    sessionUnknown: "Cette conversation n'existe plus.",
    sessionFailed: "Cette conversation n'a pas pu être chargée.",
    /** Shown beside the list when no conversation is open. */
    pick: "Choisis une conversation à gauche pour la relire.",
    /** The heading of a conversation whose first request is empty. */
    untitled: "Conversation sans demande",
    /** A call whose tool has no summary template: never its raw arguments. */
    tool: (name: string) => `Outil « ${name} »`,
    action: {
      done: "",
      agreed: ", avec ton accord",
      refused: ", refusé",
      notDone: ", non effectué",
      pending: ", interrompu",
    } satisfies Record<ActionOutcome, string>,
    actionsLabel: "Actions faites",
    end: {
      interrupted: "Réponse interrompue.",
      failed: "La réponse n'a pas abouti.",
      running: "Réponse en cours.",
    } satisfies Record<TurnEnd, string>,
    /** A notice Jarvis or a plugin said, recorded as the turn's input. */
    notice: "Annonce",
    resume: "Reprendre la conversation",
    export: "Exporter",
    delete: "Supprimer",
    /** Why « Exporter » is off: its format and place wait for the human's answer (JAR-157). */
    exportMissing: "L'export n'est pas encore disponible : son format reste à décider.",
    /** Asked before a conversation is deleted, with its number of exchanges. */
    deleteConfirm: (turns: number) =>
      `Supprimer cette conversation et ${turns === 1 ? "son échange" : `ses ${turns} échanges`} ? Ce n'est pas réversible.`,
    deleteConfirmed: "Supprimer définitivement",
    cancel: "Annuler",
    /** Why an action on the conversation failed. */
    actionFailed: {
      unknown: "Cette conversation n'existe plus.",
      unavailable: "L'historique ne peut pas être modifié pour l'instant.",
      failed: "Jarvis n'a pas pu le faire. Réessaie dans un instant.",
    } satisfies Record<SessionFailure, string>,
  },
  settings: {
    functions: "Fonctions",
    model: "Modèle et voix",
    listening: "Écoute et mémoire",
    permissions: "Autorisations",
    updates: "Mises à jour",
    privacy: "Confidentialité",
  } satisfies Record<SettingsSection, string>,
  /** « Mises à jour » (JAR-159): the version that runs, what the core reports of the update, and the one option. */
  updates: {
    title: "Mises à jour",
    currentVersion: (version: string) => `Tu utilises la version ${version}.`,
    versionUnknown: "La version qui tourne n'est pas encore connue.",
    unknown: "L'état des mises à jour n'est pas encore connu.",
    check: "Vérifier les mises à jour",
    checking: "Recherche de mises à jour…",
    checkingHelp: "Jarvis interroge les publications GitHub du projet.",
    downloading: (version: string) => `Téléchargement de la version ${version}…`,
    downloadedOf: (done: string, total: string) => `${done} sur ${total}`,
    downloaded: (done: string) => `${done} téléchargés`,
    upToDate: "Jarvis est à jour.",
    checkedAt: (date: string) => `Dernière vérification : ${date}.`,
    readyTitle: (version: string) => `Version ${version} prête`,
    readyLine: (size: string | null) =>
      size === null ? "Téléchargée, signature vérifiée." : `Téléchargée, signature vérifiée. ${size}.`,
    install: "Redémarrer et installer",
    installing: "Installation…",
    installedTitle: (version: string) => `Version ${version} installée`,
    installedLine: "Elle tourne depuis ce démarrage.",
    failedTitle: "La mise à jour a échoué",
    unavailableTitle: "Cette version de Jarvis ne peut pas se mettre à jour",
    retry: "Réessayer",
    noNotes: "Aucune note de version.",
    releases: "Les mises à jour viennent des publications GitHub du projet.",
    allReleases: "Voir toutes les versions",
    loadingSettings: "Lecture des options…",
    settingsFailed: "Les options n'ont pas pu être lues.",
    autoCheck: "Vérifier automatiquement",
    autoCheckHelp: "Toutes les 6 heures, et à chaque démarrage.",
    refused: {
      conflict: "Les réglages ont changé entre-temps : réessaie.",
      invalid: (reason: string) => `Jarvis refuse ce réglage : ${reason}.`,
      unavailable: "Le service de mise à jour de cette version ne répond pas.",
      other: (code: string) => `Jarvis n'a pas pu le faire (${code}).`,
      unreachable: "Jarvis ne répond pas : rien n'a changé.",
    },
  },
  orb: {
    /** What the orb shows, read aloud by a screen reader (the mockup's captions). */
    states: {
      rest: "Au repos, attend « Jarvis »",
      paused: "En pause, garde la conversation",
      listening: "T’écoute",
      thinking: "Réfléchit",
      speaking: "Parle",
      waiting: "Attend ta réponse",
    } satisfies Record<OrbState, string>,
    /** What each state looks like, under the six orbs of the mockup's frame. */
    captions: {
      rest: "Au repos, attend « Jarvis »",
      paused: "En pause, garde la conversation",
      listening: "T’écoute, le spectre suit ta voix",
      thinking: "Réfléchit, l’anneau accélère",
      speaking: "Parle, le cœur bat",
      waiting: "Attend ta réponse, passe à l’ambre",
    } satisfies Record<OrbState, string>,
    /** The mockup frame's title. */
    statesTitle: "Le noyau réduit, selon ce que fait Jarvis",
    /** Said by a screen reader at each wake (`listen.woke`, JAR-183). */
    woke: "Jarvis t’a entendu",
    /** The orb's right-click menu (JAR-188), the tray icon's actions too. */
    menu: {
      /** The menu's name, read by a screen reader. */
      label: "Menu de Jarvis",
      open: "Ouvrir en plein écran",
      /** The listening item, as the tray icon's: pause, resume, or start. */
      pause: "Mettre l'écoute en pause",
      resume: "Reprendre l'écoute",
      listen: "Écouter",
      stop: "Arrêter la voix",
      settings: "Réglages",
      quit: "Quitter Jarvis",
      /** The core refused an item, with its code. */
      refused: (code: string) => `Jarvis n'a pas pu le faire (${code}).`,
      /** The item never reached the core. */
      unsent: "Jarvis ne répond pas : rien n'a changé.",
    },
  },
  /** A settings section whose core does not exist yet: what is missing, and its ticket. */
  missingTitle: "Pas encore disponible",
  functions: {
    /** The full screen's chips' landmark. */
    label: "Fonctions",
    lead: "Livrées avec Jarvis et mises à jour avec lui. Désactive celles dont tu n'as pas besoin.",
    loading: "Lecture des fonctions…",
    loadFailed: "Les fonctions n'ont pas pu être lues.",
    retry: "Réessayer",
    /** Before the plugin host: the core lists no plugin and cannot switch one. */
    missing: "Les fonctions (recherche web, fichiers, documents Office, e-mails) arrivent avec le plugin hôte, JAR-7.",
    /** The host runs, with no plugin installed. */
    none: "Aucune fonction n'est installée.",
    anyHost: "internet",
    /** « Se connecte à api.search.brave.com », and what it reaches on the computer. */
    connects: (hosts: string, local: string[]) =>
      local.length === 0 ? `Se connecte à ${hosts}` : `Se connecte à ${hosts}, et accède à ${local.join(", ")}`,
    /** « Reste sur cet ordinateur : … ». */
    stays: (local: string[]) =>
      local.length === 0 ? "Reste sur cet ordinateur" : `Reste sur cet ordinateur : ${local.join(", ")}`,
    rights: {
      network: "internet",
      files: "tes fichiers, hors dossiers protégés",
      screen: "l'écran",
      system_commands: "des commandes système",
      office: "Word, PowerPoint et Excel",
      mail: "ta messagerie",
      agenda: "ton agenda",
      clipboard: "le texte sélectionné",
      conversation: "la conversation",
      notify: "des notifications",
    } satisfies Record<PluginPermission, string>,
    starting: "Démarrage…",
    restarting: (attempt: number) => `Redémarrage, essai ${attempt} sur 3`,
    failed: (reason: string) => `Coupée après trois plantages : ${reason}`,
    refused: {
      unknown: "Cette fonction n'existe plus.",
      unavailable: "Jarvis ne sait pas encore couper une fonction : cela arrive avec JAR-7.",
      other: (code: string) => `Le changement a été refusé (${code}).`,
      unreachable: "Jarvis ne répond pas : rien n'a changé.",
    },
  },
  theme: {
    title: "Thème clair",
    help: "Passe l'interface en tons clairs, pour les bureaux lumineux.",
    /** The core's theme could not be read: the switch waits for it. */
    unknown: "Le thème en cours n'a pas pu être lu.",
    refused: (code: string) => `Le thème n'a pas changé (${code}).`,
    unreachable: "Jarvis ne répond pas : le thème n'a pas changé.",
  },
  model: {
    title: "Modèle",
    lead: "Tout tourne sur cet ordinateur. Change à tout moment, sans redémarrer.",
    legend: "Choix du modèle",
    kinds: {
      standard: { title: "Standard", help: "Pour une carte graphique de 16 Go ou plus." },
      light: { title: "Léger", help: "Modèle plus petit, plus rapide, un peu moins précis." },
    } satisfies Record<ProfileKind, { title: string; help: string }>,
    loading: "Lecture des profils…",
    loadFailed: "Les profils n'ont pas pu être lus.",
    retry: "Réessayer",
    /** Applies the card chosen with the arrow keys. */
    apply: "Utiliser ce modèle",
    /** « Mémoire graphique utilisée : 14,2 Go sur 24 ». */
    vram: (used: string, total: string) => `Mémoire graphique utilisée : ${used} Go sur ${total}`,
    restarting: "Le modèle redémarre…",
    downloading: (file: string) => `Téléchargement de ${file}`,
    stopped: "Le modèle est arrêté.",
    degraded: (reason: string) => `Le modèle répond mal : ${reason}`,
    down: (reason: string) => `Le modèle ne répond plus : ${reason}`,
    refused: {
      busy: "Un changement de modèle est déjà en cours.",
      unknown: (profile: string) => `Le profil « ${profile} » n'existe plus.`,
      other: (code: string) => `Le changement a été refusé (${code}).`,
      unreachable: "Jarvis ne répond pas : le modèle n'a pas changé.",
    },
  },
  voice: {
    title: "Voix",
    wakeWord: "Réveiller Jarvis en disant son nom",
    voiceOutput: "Réponses à voix haute",
    sensitivity: "Sensibilité du réveil",
    /**
     * The slider's value for a screen reader: the core's own setting, 0 to
     * 100 (`wakeThreshold`), never the score it stands for (JAR-130).
     */
    sensitivityValue: (setting: number) =>
      setting === 0 ? "0 sur 100 : Jarvis ne se réveille plus à son nom" : `${setting} sur 100, plus haut se réveille plus facilement`,
    sensitivityOff: "Le réveil par le nom est coupé : le raccourci réveille toujours Jarvis.",
    voice: "Voix de Jarvis",
    /** A voice of `models.lock` whose model is not downloaded. */
    toDownload: (name: string) => `${name} (à télécharger)`,
    /** A voice the settings name but the core no longer lists. */
    absentVoice: (id: string) => `${id} (absente)`,
    noVoice: "Aucune voix pour cette langue : les réponses restent écrites.",
    voicesFailed: "Les voix n'ont pas pu être lues.",
    testing: "Jarvis dit une phrase avec cette voix.",
    testRefused: (reason: string) => `Test impossible : ${reason}`,
    testUnreachable: "Jarvis ne répond pas : la voix n'a pas été testée.",
    microphone: "Micro",
    systemMicrophone: "Micro du système",
    /** A microphone the system uses by default. */
    defaultDevice: (name: string) => `${name} (par défaut)`,
    /** A microphone the settings name but the system no longer lists. */
    absentDevice: (id: string) => `${id} (absent)`,
    noMicrophone: "Aucun micro trouvé : Jarvis suit celui du système dès qu'il en voit un.",
    /** `audio.devices` was refused or did not answer: the list is unknown (JAR-247). */
    devicesFailed: "Les micros n'ont pas pu être lus.",
    test: "Tester la voix",
    loading: "Lecture des réglages…",
    loadFailed: "Les réglages n'ont pas pu être lus.",
    retry: "Réessayer",
    refused: {
      conflict: "Les réglages ont changé ailleurs entre-temps : relis-les et recommence.",
      invalid: (reason: string) => `Réglage refusé : ${reason}`,
      other: (code: string) => `Le changement a été refusé (${code}).`,
      unreachable: "Jarvis ne répond pas : le réglage n'a pas changé.",
    },
  },
  listening: {
    title: "Écoute",
    lead: "Jarvis n'écoute que quand tu l'appelles. Les personnes qui parlent autour de toi sont ignorées.",
    commands: {
      wake: { say: "« Jarvis »", help: "Ouvre une conversation, ou reprend celle en pause." },
      pause: { say: "« Jarvis, pause »", help: "Arrête d'écouter et garde la conversation en cours." },
      stop: { say: "« Jarvis, stop »", help: "Arrête d'écouter et ferme la conversation." },
    } satisfies Record<ShortcutAction, { say: string; help: string }>,
    /** The keys of a command, read by a screen reader: « Raccourci : Ctrl + Espace ». */
    keys: (keys: string) => `Raccourci : ${keys}`,
    noKeys: "Aucun raccourci",
    edit: "Modifier",
    /** The edit button, read by a screen reader. */
    editLabel: (say: string) => `Modifier le raccourci de ${say}`,
    cancel: "Annuler",
    recording: "Appuie sur les touches voulues, Échap pour annuler.",
    sending: "Enregistrement…",
    loading: "Lecture des raccourcis…",
    loadFailed: "Les raccourcis n'ont pas pu être lus.",
    retry: "Réessayer",
    changed: (say: string, keys: string) => `Le raccourci de ${say} est maintenant ${keys}.`,
    state: {
      invalid: "Ces touches ne sont pas valables : ce raccourci ne marche pas.",
      refused: "Une autre application ou le système a déjà ces touches : ce raccourci ne marche pas.",
      unavailable: "Ce système ne permet pas les raccourcis globaux (par exemple sous Wayland).",
    } satisfies Record<Exclude<ShortcutState, "active">, string>,
    refused: {
      invalid: (keys: string) =>
        `${keys} : ces touches ne sont pas valables. Il faut Ctrl, Alt ou Win avec une autre touche, et pas Ctrl + Alt avec une lettre ou un chiffre, qui tape un caractère.`,
      inUse: (keys: string, say: string) => `${keys} : ces touches sont déjà celles de ${say}.`,
      system: (keys: string) => `${keys} : une autre application ou le système a déjà ces touches.`,
      unavailable: "Ce système ne permet pas les raccourcis globaux : les touches n'ont pas changé.",
      other: (code: string) => `Le changement a été refusé (${code}).`,
      unreachable: "Jarvis ne répond pas : le raccourci n'a pas changé.",
    },
    autoPause: {
      label: "Pause automatique sans échange depuis",
      seconds: (n: number) => (n === 1 ? "1 seconde" : `${n.toLocaleString("fr-FR")} secondes`),
      minutes: (n: number) => (n === 1 ? "1 minute" : `${n} minutes`),
      mixed: (minutes: number, seconds: number) => `${minutes} min ${seconds} s`,
      conflict: "Les réglages ont changé entre-temps : relis la valeur et choisis de nouveau.",
      invalid: (reason: string) => `La valeur a été refusée : ${reason}`,
      other: (code: string) => `Le changement a été refusé (${code}).`,
      unreachable: "Jarvis ne répond pas : la pause automatique n'a pas changé.",
      loadFailed: "Les réglages n'ont pas pu être lus.",
    },
  },
  memory: {
    title: "Mémoire",
    lead: "Ce que Jarvis retient d'une conversation à l'autre. Tout reste sur cet ordinateur.",
    /** « Se souvenir de mes demandes » (`CoreSettings::memory`, EF-29). */
    remember: "Se souvenir de mes demandes",
    turnedOn: "Jarvis se souviendra de tes demandes.",
    turnedOff: "Jarvis ne retiendra plus tes demandes ; les souvenirs déjà gardés restent ci-dessous.",
    /** When an item was remembered: « Retenu le 28 novembre ». */
    remembered: (day: string) => `Retenu le ${day}`,
    forget: "Oublier",
    /** Names the button for a screen reader, with the item's text. */
    forgetThis: (content: string) => `Oublier le souvenir : ${content}`,
    /** The items listed, against the total the core gives. */
    shown: (shown: number, total: number) =>
      `${shown} souvenir${shown > 1 ? "s" : ""} affiché${shown > 1 ? "s" : ""} sur ${total}`,
    more: "Afficher plus",
    loading: "Lecture des souvenirs…",
    loadingMore: "Chargement des souvenirs plus anciens…",
    loadFailed: "Les souvenirs n'ont pas pu être lus.",
    moreFailed: "Les souvenirs plus anciens n'ont pas pu être chargés.",
    retry: "Réessayer",
    empty: "Aucun souvenir pour l'instant. Jarvis garde les demandes de tes conversations passées quand « Se souvenir de mes demandes » est activé.",
    forgotten: "Souvenir oublié.",
    cleared: "Tous les souvenirs sont effacés.",
    clearAll: "Tout effacer",
    clearQuestion: (total: number) =>
      `${total > 1 ? `Effacer les ${total} souvenirs` : "Effacer ce souvenir"} ? Ce n'est pas réversible.`,
    clearConfirm: "Effacer définitivement",
    cancel: "Annuler",
    settingLoadFailed: "Les réglages n'ont pas pu être lus.",
    conflict: "Les réglages ont changé entre-temps : « Se souvenir de mes demandes » n'a pas changé.",
    refused: {
      unavailable: "La mémoire ne peut pas être modifiée pour l'instant.",
      gone: "Ce souvenir n'existe plus.",
      invalid: (reason: string) => `Le réglage a été refusé : ${reason}`,
      other: (code: string) => `Jarvis n'a pas pu le faire (${code}).`,
      unreachable: "Jarvis ne répond pas : rien n'a changé.",
    },
  },
  permissions: {
    rulesTitle: "Autorisations",
    rulesLead: "Ce que Jarvis fait sans te demander. Un « Toujours autoriser » vaut pour une valeur précise, jamais pour tout un outil qui demande confirmation.",
    validationLabel: "Jarvis te demande avant",
    validation: {
      off: "Jamais (déconseillé)",
      sensitive: "Suppression, commande, mail, invitation",
      actions: "Toute action qui change quelque chose",
      all: "Chaque outil, même pour lire",
    } satisfies Record<ValidationMode, string>,
    offWarning: "Sans validation, Jarvis supprime, envoie et lance des commandes sans te demander, même quand un texte lu sur le web ou dans un mail le pousse à le faire. Les dossiers protégés restent demandés à chaque fois.",
    offConfirm: "Couper les validations",
    offCancel: "Garder les validations",
    rulesListTitle: "Règles enregistrées",
    rulesEmpty: "Aucune règle : Jarvis demande à chaque fois que la validation le prévoit.",
    effects: {
      allow: "Toujours autorisé",
      deny: "Toujours refusé",
      ask: "Toujours demandé",
    } satisfies Record<Decision, string>,
    /** A rule on every call of a tool. */
    wholeTool: "Tous les appels de cet outil",
    /** « mail.send, valeur de /to ». */
    ruleDetail: (tool: string, argument: string) => `${tool}, valeur de ${argument}`,
    remove: "Retirer",
    /** Names the button for a screen reader: « Retirer la règle paul@… ». */
    removeRule: (what: string) => `Retirer la règle ${what}`,
    removeFolder: (folder: string) => `Retirer le dossier ${folder}`,
    removed: (what: string) => `Règle retirée : ${what}.`,
    foldersTitle: "Dossiers",
    foldersLead: "Jarvis ne touche à ces dossiers qu'avec ton accord, ou jamais.",
    forbiddenTitle: "Interdits",
    forbiddenHelp: "Refusés sans question, quoi que disent les règles et la validation.",
    forbiddenEmpty: "Aucun dossier interdit.",
    forbiddenField: "Dossier à interdire",
    forbiddenPlaceholder: "Par exemple D:\\Banque",
    forbiddenAdd: "Interdire",
    forbiddenAdded: (folder: string) => `Dossier interdit : ${folder}.`,
    forbiddenRemoved: (folder: string) => `Dossier de nouveau permis : ${folder}.`,
    alreadyListed: "Ce dossier est déjà interdit.",
    protectedTitle: "Protégés",
    protectedHelp: "Jarvis demande à chaque fois, pour cet accès seulement, même sans validation.",
    protectedEmpty: "Aucun dossier protégé.",
    dataTitle: "Données de Jarvis",
    dataHelp: "Toujours refusé : ses réglages et ses autorisations y sont. Aucune réponse ne l'ouvre.",
    loading: "Lecture des autorisations…",
    loadFailed: "Les autorisations n'ont pas pu être lues.",
    retry: "Réessayer",
    saved: "Enregistré.",
    refused: {
      conflict: "Les autorisations ont changé entre-temps (une réponse « Toujours autoriser », par exemple) : voici les nouvelles, recommence si besoin.",
      stale: "Les autorisations ont changé entre-temps et n'ont pas pu être relues : rien n'a changé, rouvre cette page.",
      invalid: (reason: string) => `Refusé par Jarvis : ${reason}`,
      other: (code: string) => `Le changement a été refusé (${code}).`,
      unreachable: "Jarvis ne répond pas : rien n'a changé.",
    },
  },
  privacy: {
    outTitle: "Ce qui sort de cet ordinateur",
    outLead: "Seules la recherche web, la mise à jour, le mail et l'agenda passent par internet.",
    /** The lead when the active profile's model is not on this computer. */
    outLeadRemote: "Tes demandes partent au modèle ci-dessous ; à part lui, seules la recherche web, la mise à jour, le mail et l'agenda passent par internet.",
    modelLocal: (address: string) => `Le modèle tourne ici (${address}) : tes demandes ne partent pas en ligne.`,
    modelRemote: (address: string) => `Le modèle de ce profil est hors de cet ordinateur, à l'adresse ${address} : tes demandes y partent.`,
    modelUnknown: "Le profil du modèle n'a pas pu être lu.",
    voice: "L'écoute, la reconnaissance et la voix tournent ici.",
    pluginsMissing: "Le détail fonction par fonction arrive avec la liste des fonctions (JAR-154).",
    pluginNetwork: "Passe par internet, sur demande",
    pluginLocal: "Reste sur cet ordinateur",
    whereTitle: "Où sont tes données",
    whereLead: "Tout est dans un dossier, sur cet ordinateur :",
    whereUnknown: "Le dossier de données n'a pas pu être lu.",
    files: [
      ["config.toml", "réglages et profils du modèle"],
      ["permissions.toml", "autorisations"],
      ["jarvis.db", "conversations et souvenirs"],
      ["plugins", "données de chaque fonction"],
      ["models", "modèles"],
      ["wakeword", "ton modèle de réveil, appris sur ta voix"],
      ["logs", "journaux"],
    ] as const,
    secrets: "Mots de passe et jetons : dans le coffre de ton système, jamais en clair ni dans un fichier.",
    logsTitle: "Journaux",
    logsRotation: "Ce que Jarvis fait, pour comprendre une panne, dans logs : un nouveau fichier tous les 10 Mo, les 5 derniers gardés.",
    logsContent: "Jamais de mot de passe, de jeton, ni le contenu de tes demandes, de tes fichiers ou de tes mails.",
    eraseTitle: "Effacer",
    eraseLead: "Ce que Jarvis garde s'efface là où il le montre.",
    memories: "Souvenirs",
    memoriesHelp: "Oublier un souvenir, ou tous : dans Écoute et mémoire.",
    memoriesOpen: "Ouvrir Écoute et mémoire",
    conversations: "Conversations",
    conversationsHelp: "Supprimer une conversation : dans l'Historique.",
    conversationsOpen: "Ouvrir l'historique",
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

/** What the central core says in each of its states. */
export const coreTexts = {
  rest: { title: "Au repos", caption: "Dis « Jarvis » pour commencer" },
  paused: { title: "En pause", caption: "La conversation est gardée" },
  listening: { title: "Je t'écoute", caption: "Parle, je suis là" },
  thinking: { title: "Je réfléchis", caption: "La réponse arrive" },
  speaking: { title: "Je parle", caption: "Dis « stop » pour m'arrêter" },
  waiting: { title: "Jarvis attend ta réponse", caption: "Dis « oui » ou « non »" },
  /** The core's name for assistive technologies. */
  label: "État de Jarvis",
  /** Under the core when less motion is asked, by the system or the setting (ENF-07, JAR-180, JAR-246). */
  stillMotion: "Animations figées : moins de mouvement demandé",
} as const;

/** The full screen's panels (JAR-144). */
export const panelTexts = {
  activity: {
    title: "Activité",
    /** The steps no longer shown, above the list. */
    earlier: (n: number) => (n === 1 ? "1 étape plus tôt" : `${n} étapes plus tôt`),
    /** What a step's right column says, by its state; a step done shows its duration. */
    state: {
      planned: "à venir",
      waiting: "ton accord",
      running: "en cours",
      failed: "échec",
      refused: "refusé",
      stopped: "arrêté",
      skipped: "non lancé",
    },
    /** A step's progress, when its tool counts: « 12/40 ». */
    progress: (done: number, total: number) => `${done}/${total}`,
  },
  sources: {
    title: "Recherche web",
    caption: (n: number) => (n === 1 ? "1 page lue pour cette réponse" : `${n} pages lues pour cette réponse`),
    more: (n: number) => (n === 1 ? "1 autre page" : `${n} autres pages`),
  },
} as const;
/** « deux » to « dix », as the mockups write a count; digits past ten. */
function frenchNumber(count: number): string {
  const words = ["", "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix"];
  return words[count] || String(count);
}
