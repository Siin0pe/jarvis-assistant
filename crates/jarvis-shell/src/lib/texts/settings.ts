// The settings: their sections, the model and the voice, the listening
// commands and the memory, the permissions, the privacy page and the
// updates. Part of `texts`.

import { msg } from "../language.svelte";
import type { SettingsSection } from "../nav/screen";
import type { DisplayMode } from "../protocol/DisplayMode";
import type { FunctionBar } from "../protocol/FunctionBar";
import type { ModelsFolderFailure } from "../protocol/ModelsFolderFailure";
import type { RecognitionModel } from "../protocol/RecognitionModel";
import type { GraphicsChoice } from "../protocol/GraphicsChoice";
import type { ScreenReading } from "../protocol/ScreenReading";
import type { ContextSize } from "../protocol/ContextSize";
import type { ShortcutAction } from "../protocol/ShortcutAction";
import type { ShortcutState } from "../protocol/ShortcutState";
import { connectionTexts } from "./connections";
import { pluginTexts } from "./plugins";
import { privacyTexts } from "./privacy";

export const settings = {
  settings: {
    get functions() { return msg("settings-settings-functions"); },
    get general() { return msg("settings-settings-general"); },
    get display() { return msg("settings-settings-display"); },
    get model() { return msg("settings-settings-model"); },
    get listening() { return msg("settings-settings-listening"); },
    get updates() { return msg("settings-settings-updates"); },
    get privacy() { return msg("settings-settings-privacy"); },
  } satisfies Record<SettingsSection, string>,
  /** « Langue »: the language of the HUD and of the answers. */
  language: {
    get title() { return msg("settings-language-title"); },
    get unknown() { return msg("settings-language-unknown"); },
  },
  /** « Mises à jour »: the version that runs, what the core reports of the update, and the one option. */
  updates: {
    get title() { return msg("settings-updates-title"); },
    /** A package's size, its number already written. */
    size: {
      gigabytes: (value: string) => msg("settings-updates-size-gigabytes", { value }),
      megabytes: (value: string) => msg("settings-updates-size-megabytes", { value }),
      kilobytes: (value: string) => msg("settings-updates-size-kilobytes", { value }),
      bytes: (value: string) => msg("settings-updates-size-bytes", { value }),
    },
    currentVersion: (version: string) => msg("settings-updates-currentVersion", { version }),
    get versionUnknown() { return msg("settings-updates-versionUnknown"); },
    get unknown() { return msg("settings-updates-unknown"); },
    get check() { return msg("settings-updates-check"); },
    get checking() { return msg("settings-updates-checking"); },
    downloading: (version: string) => msg("settings-updates-downloading", { version }),
    downloadedOf: (done: string, total: string) => msg("settings-updates-downloadedOf", { done, total }),
    downloaded: (done: string) => msg("settings-updates-downloaded", { done }),
    get upToDate() { return msg("settings-updates-upToDate"); },
    checkedAt: (date: string) => msg("settings-updates-checkedAt", { date }),
    readyTitle: (version: string) => msg("settings-updates-readyTitle", { version }),
    get install() { return msg("settings-updates-install"); },
    get installing() { return msg("settings-updates-installing"); },
    installedTitle: (version: string) => msg("settings-updates-installedTitle", { version }),
    get failedTitle() { return msg("settings-updates-failedTitle"); },
    get failedLine() { return msg("settings-updates-failedLine"); },
    get unavailableTitle() { return msg("settings-updates-unavailableTitle"); },
    get retry() { return msg("settings-updates-retry"); },
    get noNotes() { return msg("settings-updates-noNotes"); },
    get allReleases() { return msg("settings-updates-allReleases"); },
    get loadingSettings() { return msg("settings-updates-loadingSettings"); },
    get settingsFailed() { return msg("settings-updates-settingsFailed"); },
    get autoCheck() { return msg("settings-updates-autoCheck"); },
    refused: {
      get conflict() { return msg("settings-updates-refused-conflict"); },
      get invalid() { return msg("settings-updates-refused-invalid"); },
      get unavailable() { return msg("settings-updates-refused-unavailable"); },
      get other() { return msg("settings-updates-refused-other"); },
      get unreachable() { return msg("settings-updates-refused-unreachable"); },
    },
  },
  ...pluginTexts,
  ...connectionTexts,
  functionBar: {
    get title() { return msg("settings-functionBar-title"); },
    sides: {
      get left() { return msg("settings-functionBar-sides-left"); },
      get top() { return msg("settings-functionBar-sides-top"); },
      get right() { return msg("settings-functionBar-sides-right"); }
    } satisfies Record<FunctionBar, string>,
    /** The settings could not be read: the list waits for them. */
    get unknown() { return msg("settings-functionBar-unknown"); },
    refused: {
      get conflict() { return msg("settings-functionBar-refused-conflict"); },
      get other() { return msg("settings-functionBar-refused-other"); },
      get unreachable() { return msg("settings-functionBar-refused-unreachable"); },
    },
  },
  /** « Affichage »: how the main window takes the screen. */
  display: {
    minimalView: {
      get title() { return msg("settings-display-minimalView-title"); },
      get help() { return msg("settings-display-minimalView-help"); },
    },
    homeLines: {
      get title() { return msg("settings-display-homeLines-title"); },
      get help() { return msg("settings-display-homeLines-help"); },
      get disabled() { return msg("settings-display-homeLines-disabled"); },
    },
    mode: {
      get title() { return msg("settings-display-mode-title"); },
      names: {
        get fullscreen() { return msg("settings-display-mode-names-fullscreen"); },
        get borderless() { return msg("settings-display-mode-names-borderless"); },
        get windowed() { return msg("settings-display-mode-names-windowed"); },
      } satisfies Record<DisplayMode, string>,
      help: {
        get fullscreen() { return msg("settings-display-mode-help-fullscreen"); },
        get borderless() { return msg("settings-display-mode-help-borderless"); },
        get windowed() { return msg("settings-display-mode-help-windowed"); },
      } satisfies Record<DisplayMode, string>,
    },
    screen: {
      get title() { return msg("settings-display-screen-title"); },
      primary: (size: string | null) =>
        size === null ? msg("settings-display-screen-primaryUnsized") : msg("settings-display-screen-primarySized", { size }),
      /** Another screen, by its place from left to right. */
      numbered: (place: number, size: string) => msg("settings-display-screen-numbered", { place, size }),
      /** A chosen screen no longer found: unplugged, or named anew by the system. */
      get missing() { return msg("settings-display-screen-missing"); },
      get missingHelp() { return msg("settings-display-screen-missingHelp"); },
      get alone() { return msg("settings-display-screen-alone"); },
    },
    resolution: {
      get title() { return msg("settings-display-resolution-title"); },
      own: (size: string) => msg("settings-display-resolution-own", { size }),
      get help() { return msg("settings-display-resolution-help"); },
    },
    windowSize: {
      get title() { return msg("settings-display-windowSize-title"); },
      get own() { return msg("settings-display-windowSize-own"); },
      get help() { return msg("settings-display-windowSize-help"); },
    },
    /** The settings could not be read: the list waits for them. */
    get unknown() { return msg("settings-display-unknown"); },
    /** The screens could not be read: their rows are left out. */
    get screensUnknown() { return msg("settings-display-screensUnknown"); },
    refused: {
      get conflict() { return msg("settings-display-refused-conflict"); },
      get other() { return msg("settings-display-refused-other"); },
      get unreachable() { return msg("settings-display-refused-unreachable"); },
    },
  },
  theme: {
    get title() { return msg("settings-theme-title"); },
    /** The core's theme could not be read: the switch waits for it. */
    get unknown() { return msg("settings-theme-unknown"); },
    get refused() { return msg("settings-theme-refused"); },
    get unreachable() { return msg("settings-theme-unreachable"); },
  },
  model: {
    get title() { return msg("settings-model-title"); },
    get legend() { return msg("settings-model-legend"); },
    /** A GGUF file the user brought (`profile.add`). */
    get custom() { return msg("settings-model-custom"); },
    /** A catalogue profile shown before the catalogue list has arrived. */
    get local() { return msg("settings-model-local"); },
    get loading() { return msg("settings-model-loading"); },
    get loadFailed() { return msg("settings-model-loadFailed"); },
    get retry() { return msg("settings-model-retry"); },
    /** Applies the card chosen with the arrow keys. */
    get apply() { return msg("settings-model-apply"); },
    /** The new profile's files are not listed yet (list cleared, or another download finishing). */
    get checking() { return msg("settings-model-checking"); },
    get restarting() { return msg("settings-model-restarting"); },
    get downloading() { return msg("settings-model-downloading"); },
    get stopped() { return msg("settings-model-stopped"); },
    get degraded() { return msg("settings-model-degraded"); },
    get down() { return msg("settings-model-down"); },
    refused: {
      get busy() { return msg("settings-model-refused-busy"); },
      unknown: (profile: string) => msg("settings-model-refused-unknown", { profile }),
      get other() { return msg("settings-model-refused-other"); },
      get unreachable() { return msg("settings-model-refused-unreachable"); },
    },
  },
  /** « Dossier des modèles » (`modelsFolder.*`, ADR-0243): where the models live and moving them. */
  modelsFolder: {
    get title() { return msg("settings-modelsFolder-title"); },
    get loading() { return msg("settings-modelsFolder-loading"); },
    get loadFailed() { return msg("settings-modelsFolder-loadFailed"); },
    get retry() { return msg("settings-modelsFolder-retry"); },
    get open() { return msg("settings-modelsFolder-open"); },
    get openFailed() { return msg("settings-modelsFolder-openFailed"); },
    get move() { return msg("settings-modelsFolder-move"); },
    get other() { return msg("settings-modelsFolder-other"); },
    get default() { return msg("settings-modelsFolder-default"); },
    get pickTitle() { return msg("settings-modelsFolder-pickTitle"); },
    /** « Taille : 12,4 Go. Libre sur le disque : 310,2 Go. » */
    size: (size: string, free: string | null) =>
      free === null ? msg("settings-modelsFolder-sizeAlone", { size }) : msg("settings-modelsFolder-sizeAndFree", { size, free }),
    /** « 12,4 Go nécessaires, 310,2 Go libres. » */
    places: (needed: string, free: string | null) =>
      free === null ? msg("settings-modelsFolder-needed", { needed }) : msg("settings-modelsFolder-neededAndFree", { needed, free }),
    get missing() { return msg("settings-modelsFolder-missing"); },
    moving: (destination: string) => msg("settings-modelsFolder-moving", { destination }),
    progress: (done: string, total: string) => msg("settings-modelsFolder-progress", { done, total }),
    get cancel() { return msg("settings-modelsFolder-cancel"); },
    get cancelFailed() { return msg("settings-modelsFolder-cancelFailed"); },
    get restarting() { return msg("settings-modelsFolder-restarting"); },
    get cancelled() { return msg("settings-modelsFolder-cancelled"); },
    get failed() { return msg("settings-modelsFolder-failed"); },
    failures: {
      get busy() { return msg("settings-modelsFolder-failures-busy"); },
      get invalid() { return msg("settings-modelsFolder-failures-invalid"); },
      get current() { return msg("settings-modelsFolder-failures-current"); },
      get protected() { return msg("settings-modelsFolder-failures-protected"); },
      get read_only() { return msg("settings-modelsFolder-failures-read_only"); },
      get disk_full() { return msg("settings-modelsFolder-failures-disk_full"); },
      get conflict() { return msg("settings-modelsFolder-failures-conflict"); },
      get symlink() { return msg("settings-modelsFolder-failures-symlink"); },
      get verify() { return msg("settings-modelsFolder-failures-verify"); },
      get store() { return msg("settings-modelsFolder-failures-store"); },
      get folder() { return msg("settings-modelsFolder-failures-folder"); },
      get other() { return msg("settings-modelsFolder-failures-other"); },
    } satisfies Record<ModelsFolderFailure, string>,
    get refused() { return msg("settings-modelsFolder-refused"); },
    get unreachable() { return msg("settings-modelsFolder-unreachable"); },
  },
  /** « Lecture de l'écran » (`CoreSettings::screenReading`, ADR-0242): projector on the GPU. */
  screenReading: {
    get title() { return msg("settings-screenReading-title"); },
    choices: {
      fast: {
        get title() { return msg("settings-screenReading-choices-fast-title"); },
        get help() { return msg("settings-screenReading-choices-fast-help"); }
      },
      precise: {
        get title() { return msg("settings-screenReading-choices-precise-title"); },
        get help() { return msg("settings-screenReading-choices-precise-help"); }
      },
    } satisfies Record<ScreenReading, { title: string; help: string }>,
    /** Applies the choice moved with the arrow keys. */
    get apply() { return msg("settings-screenReading-apply"); },
    get conflict() { return msg("settings-screenReading-conflict"); },
    get other() { return msg("settings-screenReading-other"); },
    get unreachable() { return msg("settings-screenReading-unreachable"); },
  },
  /** « Contexte » (`CoreSettings::contextSize`): what the model holds at once. */
  contextSize: {
    get title() { return msg("settings-contextSize-title"); },
    get intro() { return msg("settings-contextSize-intro"); },
    choices: {
      automatic: {
        get title() { return msg("settings-contextSize-choices-automatic-title"); },
        get help() { return msg("settings-contextSize-choices-automatic-help"); }
      },
      "32k": {
        get title() { return msg("settings-contextSize-choices-32k-title"); },
        get help() { return msg("settings-contextSize-choices-32k-help"); }
      },
      "128k": {
        get title() { return msg("settings-contextSize-choices-128k-title"); },
        get help() { return msg("settings-contextSize-choices-128k-help"); },
      },
      "256k": {
        get title() { return msg("settings-contextSize-choices-256k-title"); },
        get help() { return msg("settings-contextSize-choices-256k-help"); },
      },
    } satisfies Record<ContextSize, { title: string; help: string }>,
    /** The size the running model was launched with, in thousands of tokens (« 128k »). */
    used: (tokens: number) => msg("settings-contextSize-used", { thousands: String(Math.round(tokens / 1024)) }),
    /** A model the user brought is not sized by this setting. */
    get brought() { return msg("settings-contextSize-brought"); },
    /** Applies the choice moved with the arrow keys. */
    get apply() { return msg("settings-contextSize-apply"); },
    get conflict() { return msg("settings-contextSize-conflict"); },
    get other() { return msg("settings-contextSize-other"); },
    get unreachable() { return msg("settings-contextSize-unreachable"); },
  },
  /** « Carte graphique » (`CoreSettings::graphics`, ADR-0242): what the model runs on. */
  graphics: {
    get title() { return msg("settings-graphics-title"); },
    choices: {
      automatic: {
        get title() { return msg("settings-graphics-choices-automatic-title"); },
        get help() { return msg("settings-graphics-choices-automatic-help"); }
      },
      cuda: {
        get title() { return msg("settings-graphics-choices-cuda-title"); },
        get help() { return msg("settings-graphics-choices-cuda-help"); }
      },
      vulkan: {
        get title() { return msg("settings-graphics-choices-vulkan-title"); },
        get help() { return msg("settings-graphics-choices-vulkan-help"); }
      },
      processor: {
        get title() { return msg("settings-graphics-choices-processor-title"); },
        get help() { return msg("settings-graphics-choices-processor-help"); }
      },
    } satisfies Record<GraphicsChoice, { title: string; help: string }>,
    /** Applies the choice moved with the arrow keys. */
    get apply() { return msg("settings-graphics-apply"); },
    get conflict() { return msg("settings-graphics-conflict"); },
    get other() { return msg("settings-graphics-other"); },
    get unreachable() { return msg("settings-graphics-unreachable"); },
  },
  voice: {
    get title() { return msg("settings-voice-title"); },
    get wakeWord() { return msg("settings-voice-wakeWord"); },
    get voiceOutput() { return msg("settings-voice-voiceOutput"); },
    /** Waking on the name is off: nothing is transcribed at rest. */
    get wakeWordOff() { return msg("settings-voice-wakeWordOff"); },
    /** Push to talk is on: the name wakes nobody. */
    get wakeWordPushToTalk() { return msg("settings-voice-wakeWordPushToTalk"); },
    get pushToTalk() { return msg("settings-voice-pushToTalk"); },
    get pushToTalkHelp() { return msg("settings-voice-pushToTalkHelp"); },
    get voice() { return msg("settings-voice-voice"); },
    /** The voice in use while its model downloads. */
    downloading: (name: string) => msg("settings-voice-downloading", { name }),
    get noVoice() { return msg("settings-voice-noVoice"); },
    get voicesFailed() { return msg("settings-voice-voicesFailed"); },
    get testRefused() { return msg("settings-voice-testRefused"); },
    /** `voice.test` while Jarvis answers. */
    get testBusy() { return msg("settings-voice-testBusy"); },
    get testUnreachable() { return msg("settings-voice-testUnreachable"); },
    /** The voice to test is not downloaded and the HUD has no sample of it. */
    get testNotDownloaded() { return msg("settings-voice-testNotDownloaded"); },
    get microphone() { return msg("settings-voice-microphone"); },
    get systemMicrophone() { return msg("settings-voice-systemMicrophone"); },
    /** A microphone the system uses by default. */
    defaultDevice: (name: string) => msg("settings-voice-defaultDevice", { name }),
    /** A microphone the settings name but the system no longer lists. */
    absentDevice: (id: string) => msg("settings-voice-absentDevice", { id }),
    get noMicrophone() { return msg("settings-voice-noMicrophone"); },
    /** A noise suppressor reshapes the voice on the microphone in use. */
    get processed() { return msg("settings-voice-processed"); },
    /** Switches to the direct microphone, named. */
    useDirect: (name: string) => msg("settings-voice-useDirect", { name }),
    /** `audio.devices` was refused or did not answer: the list is unknown. */
    get devicesFailed() { return msg("settings-voice-devicesFailed"); },
    get trial() { return msg("settings-voice-trial"); },
    get test() { return msg("settings-voice-test"); },
    /** The test of the voice was accepted, or its sample plays. */
    get testStarted() { return msg("settings-voice-testStarted"); },
    get loading() { return msg("settings-voice-loading"); },
    get loadFailed() { return msg("settings-voice-loadFailed"); },
    get retry() { return msg("settings-voice-retry"); },
    refused: {
      get conflict() { return msg("settings-voice-refused-conflict"); },
      get invalid() { return msg("settings-voice-refused-invalid"); },
      get other() { return msg("settings-voice-refused-other"); },
      get unreachable() { return msg("settings-voice-refused-unreachable"); },
    },
  },
  listening: {
    get title() { return msg("settings-listening-title"); },
    commands: {
      wake: {
        get say() { return msg("settings-listening-commands-wake-say"); },
        get help() { return msg("settings-listening-commands-wake-help"); }
      },
      pause: {
        get say() { return msg("settings-listening-commands-pause-say"); },
        get help() { return msg("settings-listening-commands-pause-help"); }
      },
      stop: {
        get say() { return msg("settings-listening-commands-stop-say"); },
        get help() { return msg("settings-listening-commands-stop-help"); }
      },
    } satisfies Record<ShortcutAction, { say: string; help: string }>,
    /** The keys of a command, read by a screen reader: « Raccourci : Ctrl + Espace ». */
    keys: (keys: string) => msg("settings-listening-keys", { keys }),
    get noKeys() { return msg("settings-listening-noKeys"); },
    get edit() { return msg("settings-listening-edit"); },
    /** The edit button, read by a screen reader. */
    editLabel: (say: string) => msg("settings-listening-editLabel", { say }),
    get cancel() { return msg("settings-listening-cancel"); },
    get recording() { return msg("settings-listening-recording"); },
    get sending() { return msg("settings-listening-sending"); },
    get loading() { return msg("settings-listening-loading"); },
    get loadFailed() { return msg("settings-listening-loadFailed"); },
    get retry() { return msg("settings-listening-retry"); },
    changed: (say: string, keys: string) => msg("settings-listening-changed", { say, keys }),
    state: {
      get invalid() { return msg("settings-listening-state-invalid"); },
      get refused() { return msg("settings-listening-state-refused"); },
      get unavailable() { return msg("settings-listening-state-unavailable"); },
    } satisfies Record<Exclude<ShortcutState, "active">, string>,
    refused: {
      invalid: (keys: string, superKey: string) => msg("settings-listening-refused-invalid", { keys, superKey }),
      inUse: (keys: string, say: string) => msg("settings-listening-refused-inUse", { keys, say }),
      system: (keys: string) => msg("settings-listening-refused-system", { keys }),
      get unavailable() { return msg("settings-listening-refused-unavailable"); },
      get other() { return msg("settings-listening-refused-other"); },
      get unreachable() { return msg("settings-listening-refused-unreachable"); },
    },
    autoPause: {
      get label() { return msg("settings-listening-autoPause-label"); },
      seconds: (n: number) => msg("settings-listening-autoPause-seconds", { count: n }),
      minutes: (n: number) => msg("settings-listening-autoPause-minutes", { count: n }),
      mixed: (minutes: number, seconds: number) => msg("settings-listening-autoPause-mixed", { minutes, seconds }),
      get conflict() { return msg("settings-listening-autoPause-conflict"); },
      get invalid() { return msg("settings-listening-autoPause-invalid"); },
      get other() { return msg("settings-listening-autoPause-other"); },
      get unreachable() { return msg("settings-listening-autoPause-unreachable"); },
      get loadFailed() { return msg("settings-listening-autoPause-loadFailed"); },
    },
  },
  /** « Modèle de reconnaissance » (`CoreSettings::recognitionModel`, ADR-0244). */
  recognition: {
    get label() { return msg("settings-recognition-label"); },
    get help() { return msg("settings-recognition-help"); },
    models: {
      get light() { return msg("settings-recognition-models-light"); },
      get medium() { return msg("settings-recognition-models-medium"); },
      get heavy() { return msg("settings-recognition-models-heavy"); },
    } satisfies Record<RecognitionModel, string>,
    /** What each model downloads beside the light one, which every install holds. */
    sizes: {
      light: null,
      get medium() { return msg("settings-recognition-sizes-medium"); },
      get heavy() { return msg("settings-recognition-sizes-heavy"); },
    } satisfies Record<RecognitionModel, string | null>,
    /** A model not downloaded yet: « Lourd (490 Mo à télécharger) ». */
    toDownload: (name: string, size: string) => msg("settings-recognition-toDownload", { name, size }),
    /** The model recommended for the processor (ADR-0243): « Moyen (150 Mo à télécharger) · recommandé ». */
    recommended: (label: string) => msg("settings-recognition-recommended", { label }),
    /** The model chosen while it downloads: « Lourd (en cours) ». */
    inProgress: (name: string) => msg("settings-recognition-inProgress", { name }),
    downloading: (percent: number) => msg("settings-recognition-downloading", { percent }),
    get downloadFailed() { return msg("settings-recognition-downloadFailed"); },
    get conflict() { return msg("settings-recognition-conflict"); },
    get other() { return msg("settings-recognition-other"); },
    get unreachable() { return msg("settings-recognition-unreachable"); },
  },
  memory: {
    get title() { return msg("settings-memory-title"); },
    /** « Retenir tes demandes » (`CoreSettings::memory`, EF-29). */
    get remember() { return msg("settings-memory-remember"); },
    /** Said once « Retenir tes demandes » is turned off. */
    get turnedOff() { return msg("settings-memory-turnedOff"); },
    /** When an item was remembered: « Retenu le 28 novembre ». */
    remembered: (day: string) => msg("settings-memory-remembered", { day }),
    /** Names a procedure's task above its steps: « Procédure · fiche de révision ». */
    procedureFor: (task: string) => msg("settings-memory-procedureFor", { task }),
    procedureLabel: (task: string, content: string) =>
      msg("settings-memory-procedureLabel", { task, content }),
    get edit() { return msg("settings-memory-edit"); },
    /** Names the button for a screen reader, with the item's text. */
    editThis: (content: string) => msg("settings-memory-editThis", { content }),
    /** Names the field that takes the text's place. */
    get editField() { return msg("settings-memory-editField"); },
    get save() { return msg("settings-memory-save"); },
    get corrected() { return msg("settings-memory-corrected"); },
    get forget() { return msg("settings-memory-forget"); },
    /** Names the button for a screen reader, with the item's text. */
    forgetThis: (content: string) => msg("settings-memory-forgetThis", { content }),
    /** The items listed, against the total the core gives. */
    shown: (shown: number, total: number) => msg("settings-memory-shown", { count: shown, total }),
    get more() { return msg("settings-memory-more"); },
    get loading() { return msg("settings-memory-loading"); },
    get loadingMore() { return msg("settings-memory-loadingMore"); },
    get loadFailed() { return msg("settings-memory-loadFailed"); },
    get moreFailed() { return msg("settings-memory-moreFailed"); },
    get retry() { return msg("settings-memory-retry"); },
    get empty() { return msg("settings-memory-empty"); },
    get forgotten() { return msg("settings-memory-forgotten"); },
    get cleared() { return msg("settings-memory-cleared"); },
    get clearAll() { return msg("settings-memory-clearAll"); },
    clearQuestion: (total: number) => msg("settings-memory-clearQuestion", { count: total }),
    get clearConfirm() { return msg("settings-memory-clearConfirm"); },
    get cancel() { return msg("settings-memory-cancel"); },
    get settingLoadFailed() { return msg("settings-memory-settingLoadFailed"); },
    get conflict() { return msg("settings-memory-conflict"); },
    refused: {
      get unavailable() { return msg("settings-memory-refused-unavailable"); },
      get gone() { return msg("settings-memory-refused-gone"); },
      get exists() { return msg("settings-memory-refused-exists"); },
      get invalid() { return msg("settings-memory-refused-invalid"); },
      get other() { return msg("settings-memory-refused-other"); },
      get unreachable() { return msg("settings-memory-refused-unreachable"); },
    },
  },
  permissions: {
    get remove() { return msg("settings-permissions-remove"); },
    removeFolder: (folder: string) => msg("settings-permissions-removeFolder", { folder }),
    get foldersTitle() { return msg("settings-permissions-foldersTitle"); },
    get folderDeletion() { return msg("settings-permissions-folderDeletion"); },
    get folderDeletionHelp() { return msg("settings-permissions-folderDeletionHelp"); },
    get folderDeletionOn() { return msg("settings-permissions-folderDeletionOn"); },
    get folderDeletionOff() { return msg("settings-permissions-folderDeletionOff"); },
    get forbiddenTitle() { return msg("settings-permissions-forbiddenTitle"); },
    get forbiddenHelp() { return msg("settings-permissions-forbiddenHelp"); },
    get forbiddenEmpty() { return msg("settings-permissions-forbiddenEmpty"); },
    get forbiddenField() { return msg("settings-permissions-forbiddenField"); },
    get forbiddenPlaceholder() { return msg("settings-permissions-forbiddenPlaceholder"); },
    get forbiddenAdd() { return msg("settings-permissions-forbiddenAdd"); },
    forbiddenAdded: (folder: string) => msg("settings-permissions-forbiddenAdded", { folder }),
    forbiddenRemoved: (folder: string) => msg("settings-permissions-forbiddenRemoved", { folder }),
    get alreadyListed() { return msg("settings-permissions-alreadyListed"); },
    get protectedTitle() { return msg("settings-permissions-protectedTitle"); },
    get protectedHelp() { return msg("settings-permissions-protectedHelp"); },
    get protectedEmpty() { return msg("settings-permissions-protectedEmpty"); },
    get dataTitle() { return msg("settings-permissions-dataTitle"); },
    get dataHelp() { return msg("settings-permissions-dataHelp"); },
    get loading() { return msg("settings-permissions-loading"); },
    get loadFailed() { return msg("settings-permissions-loadFailed"); },
    get retry() { return msg("settings-permissions-retry"); },
    refused: {
      get conflict() { return msg("settings-permissions-refused-conflict"); },
      get stale() { return msg("settings-permissions-refused-stale"); },
      get invalid() { return msg("settings-permissions-refused-invalid"); },
      get other() { return msg("settings-permissions-refused-other"); },
      get unreachable() { return msg("settings-permissions-refused-unreachable"); },
    },
  },
  privacy: privacyTexts,
} as const;
