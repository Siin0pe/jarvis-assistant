// The first-launch journey's texts (ADR-0072, ADR-0129): the
// eight steps' names, a short lead where one is needed, the folder step's
// words, the welcome step's line, the machine step's facts and advice, the
// ready step's shortcuts and example, and the frame's way through. The core
// sends the list and the current step; these are the words it is shown with.

import { msg } from "../language.svelte";
import type { Lang } from "../protocol/Lang";
import type { ModelsFolderProblem } from "../protocol/ModelsFolderProblem";
import type { ModelStrength } from "../protocol/ModelStrength";
import type { OnboardingStep } from "../protocol/OnboardingStep";

/** Optional variant label when a retired tier shares the model name of a tier on offer (ADR-0123). */
const MODEL_VARIANTS = {
  toolUse: null,
  balanced: null,
  get precision() { return msg("journey-precision"); },
  largeDense: null,
  mostCapable: null,
  get fastLarge() { return msg("journey-fastLarge"); },
  denseCapable: null,
} satisfies Record<ModelStrength, string | null>;

export const onboardingTexts = {
  /** The rail's accessible name. */
  get rail() { return msg("journey-rail"); },
  steps: {
    get folder() { return msg("journey-steps-folder"); },
    get welcome() { return msg("journey-steps-welcome"); },
    get machine() { return msg("journey-steps-machine"); },
    get model() { return msg("journey-steps-model"); },
    get voice() { return msg("journey-steps-voice"); },
    get microphone() { return msg("journey-steps-microphone"); },
    get download() { return msg("journey-steps-download"); },
    get ready() { return msg("journey-steps-ready"); },
  } satisfies Record<OnboardingStep, string>,
  /**
   * What the user does on each step, in the second person, as the rest of
   * the HUD; `null` where the step's title and content are enough.
   */
  leads: {
    get folder() { return msg("journey-leads-folder"); },
    welcome: null,
    machine: null,
    get model() { return msg("journey-leads-model"); },
    get voice() { return msg("journey-leads-voice"); },
    get microphone() { return msg("journey-leads-microphone"); },
    get download() { return msg("journey-leads-download"); },
    get ready() { return msg("journey-leads-ready"); },
  } satisfies Record<OnboardingStep, string | null>,
  /**
   * The first step: where the heavy models go, the folder's disk, its free
   * space and the space the proposed model needs (ADR-0129).
   */
  folderStep: {
    get reading() { return msg("journey-folderStep-reading"); },
    get disk() { return msg("journey-folderStep-disk"); },
    get folder() { return msg("journey-folderStep-folder"); },
    get free() { return msg("journey-folderStep-free"); },
    get needed() { return msg("journey-folderStep-needed"); },
    get nothing() { return msg("journey-folderStep-nothing"); },
    get unknown() { return msg("journey-folderStep-unknown"); },
    get change() { return msg("journey-folderStep-change"); },
    get pickTitle() { return msg("journey-folderStep-pickTitle"); },
    get note() { return msg("journey-folderStep-note"); },
    get locked() { return msg("journey-folderStep-locked"); },
    /** The card's own model does not fit the disk; a lighter one does. */
    get lighter() { return msg("journey-folderStep-lighter"); },
    get noRoom() { return msg("journey-folderStep-noRoom"); },
    refused: {
      get invalid() { return msg("journey-folderStep-refused-invalid"); },
      get own_folder() { return msg("journey-folderStep-refused-own_folder"); },
      get not_writable() { return msg("journey-folderStep-refused-not_writable"); },
      get disk_full() { return msg("journey-folderStep-refused-disk_full"); },
      get unavailable() { return msg("journey-folderStep-refused-unavailable"); },
    } satisfies Record<ModelsFolderProblem, string>,
  },
  /** The welcome step: what Jarvis does, in one line. */
  welcome: {
    get what() { return msg("journey-welcome-what"); },
  },
  /** The machine step, drawn from `OnboardingState.machine`, never guessed. */
  machine: {
    get reading() { return msg("journey-machine-reading"); },
    parts: {
      get card() { return msg("journey-machine-parts-card"); },
      get processor() { return msg("journey-machine-parts-processor"); },
      get memory() { return msg("journey-machine-parts-memory"); },
    },
    units: {
      get videoMemory() { return msg("journey-machine-units-videoMemory"); },
      get memory() { return msg("journey-machine-units-memory"); },
      cores: (count: number) => msg("journey-machine-units-cores", { count }),
      threads: (count: number) => msg("journey-machine-units-threads", { count }),
    },
    driver: (version: string) => msg("journey-machine-driver", { version }),
    advice: {
      get noCard() { return msg("journey-machine-advice-noCard"); },
      get memoryUnread() { return msg("journey-machine-advice-memoryUnread"); },
      get belowSmallest() { return msg("journey-machine-advice-belowSmallest"); },
      driverTooOld: (minimum: number) => msg("journey-machine-advice-driverTooOld", { minimum: String(minimum) }),
    },
  },
  /** What a screen reader hears when the step changes. */
  announce: (position: number, total: number, title: string) => msg("journey-announce", { position, total, title }),
  get previous() { return msg("journey-previous"); },
  get next() { return msg("journey-next"); },
  /**
   * The microphone step may be passed (ADR-0072 point 2): its primary
   * button says so until Jarvis heard its name.
   */
  get pass() { return msg("journey-pass"); },
  /** The last step ends the journey (`onboarding.finish`). */
  get finish() { return msg("journey-finish"); },
  /**
   * A move the core refused. Its reason is the core's English; the HUD says
   * what the user can act on, and names the step asked for.
   */
  refused: (step: string) => msg("journey-refused", { step }),
  /** A command the core never received (the bridge is down). */
  get unreachable() { return msg("shared-unreachable"); },
  /** The preselected profile could not be written when the model step was left. */
  get profileRefused() { return msg("journey-profileRefused"); },
  /**
   * « Le modèle »: the model the card proposes first, the rest of the
   * catalogue folded, and the user's own GGUF file. The core decides what fits;
   * the step only shows it and reports the choice.
   */
  modelStep: {
    /** The list's accessible name. */
    get list() { return msg("journey-modelStep-list"); },
    /** The download size, on a row. */
    download: (size: string) => msg("journey-modelStep-download", { size }),
    /** The minimum video memory, and the RAM offload note above 8 GB. */
    memory: (gib: number) => msg(gib > 8 ? "journey-modelStep-memoryOffload" : "journey-modelStep-memoryFrom", { gib }),
    /** A row's facts: the minimum memory and its download. */
    detail: (memory: string, size: string) => msg("journey-modelStep-detail", { memory, size }),
    /** The recommended model's mark. */
    get proposed() { return msg("journey-modelStep-proposed"); },
    /** The fold that holds every model but the recommended one. */
    get others() { return msg("journey-modelStep-others"); },
    /**
     * Why a model larger than the card cannot be chosen: the card it asks
     * for, and the user's card's memory when the core read it (« 8 Go »).
     */
    tooBig: (gib: number, has: string | null) =>
      has === null ? msg("journey-modelStep-tooBigUnread", { gib }) : msg("journey-modelStep-tooBigRead", { gib, has }),
    /** Why a model the disk has no room for cannot be chosen. */
    get noRoom() { return msg("journey-modelStep-noRoom"); },
    /** Leaving the step with a model the disk has no room for. */
    get chosenNoRoom() { return msg("journey-modelStep-chosenNoRoom"); },
    /** Each model's displayed title: its name from the catalogue, plus its variant when shared. */
    title: (name: string, strength: ModelStrength) => {
      const variant = MODEL_VARIANTS[strength];
      return variant === null ? name : msg("journey-modelStep-titleVariant", { name, variant });
    },
    /** What each model brings, in one line. */
    strengths: {
      get toolUse() { return msg("journey-modelStep-strengths-toolUse"); },
      get balanced() { return msg("journey-modelStep-strengths-balanced"); },
      get precision() { return msg("journey-modelStep-strengths-precision"); },
      get largeDense() { return msg("journey-modelStep-strengths-largeDense"); },
      get mostCapable() { return msg("journey-modelStep-strengths-mostCapable"); },
      get fastLarge() { return msg("journey-modelStep-strengths-fastLarge"); },
      get denseCapable() { return msg("journey-modelStep-strengths-denseCapable"); },
    } satisfies Record<ModelStrength, string>,
    /** A GGUF file of the user's own. */
    get bring() { return msg("journey-modelStep-bring"); },
    /** What the button accepts, under it: one GGUF file of a conversation model. */
    get bringHint() { return msg("journey-modelStep-bringHint"); },
    /** The brought model is larger than the card holds: accepted, runs slower. */
    get exceedsCard() { return msg("journey-modelStep-exceedsCard"); },
    /** The file picker's title. */
    get pickTitle() { return msg("journey-modelStep-pickTitle"); },
    /** The file picker's filter. */
    get pickFilter() { return msg("journey-modelStep-pickFilter"); },
    /** The brought model's name before the user picks a file. */
    get custom() { return msg("journey-modelStep-custom"); },
    /** The core refused the file: one part of a model in several files. */
    splitGguf: (file: string) => msg("journey-modelStep-splitGguf", { file }),
    /** The core refused the file: its header is not a GGUF one. */
    notGguf: (file: string) => msg("journey-modelStep-notGguf", { file }),
    /** The file cannot be read, or its path is not one Jarvis accepts. */
    get unreadable() { return msg("journey-modelStep-unreadable"); },
    /** `profile.list` could not be read (the log has the refusal's code). */
    get failed() { return msg("journey-modelStep-failed"); },
    get retry() { return msg("journey-modelStep-retry"); },
    /** `profile.add` while the core checks the file. */
    get checking() { return msg("journey-modelStep-checking"); },
    /** A `profile.select` the core refused (a switch is already running). */
    get refused() { return msg("journey-modelStep-refused"); },
  },
  /**
   * The « Langue et voix » step: the language of the voice and of
   * the answers, the voice of that language among `models.lock`'s, and the
   * test listen.
   */
  voiceStep: {
    /** The two groups' names. */
    get language() { return msg("journey-voiceStep-language"); },
    get voice() { return msg("journey-voiceStep-voice"); },
    /** A language of the journey, by its name in the current one. */
    languageName: (language: Lang) => msg(`journey-voiceStep-languages-${language}`),
    /** The voice in use while its model downloads, on its row. */
    get downloading() { return msg("journey-voiceStep-downloading"); },
    /** The test listen's button. */
    get test() { return msg("journey-voiceStep-test"); },
    /**
     * The chosen voice is not downloaded: under the test button, and in its
     * place when the HUD has no sample of that voice.
     */
    notDownloaded: (name: string) => msg("journey-voiceStep-notDownloaded", { name }),
    /** `voice.list` has no voice for this language: nothing to test. */
    get noVoice() { return msg("journey-voiceStep-noVoice"); },
    /** `voice.list` while it is read. */
    get loading() { return msg("journey-voiceStep-loading"); },
    /** `voice.list` could not be read (the log has the refusal's code). */
    get failed() { return msg("journey-voiceStep-failed"); },
    get retry() { return msg("journey-voiceStep-retry"); },
  },
  /** The discreet line the frame carries during the steps after the choice. */
  download: {
    /** The bar's visible and accessible name. */
    get name() { return msg("journey-download-name"); },
    /** The share done: « 61 % ». */
    percent: (share: number) => msg("journey-download-percent", { share }),
    /** In place of the time left, when the download stands still. */
    get paused() { return msg("journey-download-paused"); },
    get failed() { return msg("journey-download-failed"); },
    /** Under the bar, on the microphone step, while Jarvis cannot hear his name yet. */
    get wakeLater() { return msg("journey-download-wakeLater"); },
  },
  /** The microphone and wake-word step. */
  microphone: {
    /** The microphone list's label. */
    get choose() { return msg("journey-microphone-choose"); },
    /** The level meter's visible and accessible name. */
    get level() { return msg("journey-microphone-level"); },
    /** The step waits for one « Jarvis ». */
    get waiting() { return msg("journey-microphone-waiting"); },
    /** The wake word was heard. */
    get heard() { return msg("journey-microphone-heard"); },
    /** Nothing was heard within the step's wait (`WAKE_WAIT_MS`). */
    get timeout() { return msg("journey-microphone-timeout"); },
    get retry() { return msg("journey-microphone-retry"); },
    /** `audio.devices` listed nothing. */
    get noMicrophone() { return msg("journey-microphone-noMicrophone"); },
    /** `audio.devices` was refused or did not answer. */
    get devicesFailed() { return msg("journey-microphone-devicesFailed"); },
    /** The settings, where the chosen microphone is kept, could not be read. */
    get settingsFailed() { return msg("journey-microphone-settingsFailed"); },
    get loading() { return msg("journey-microphone-loading"); },
  },
  /** The last step: the user's own shortcuts, an example, the end. */
  ready: {
    /** Above the shortcuts, each with the keys the core reports. */
    get shortcuts() { return msg("journey-ready-shortcuts"); },
    /** While the first snapshot's shortcuts have not arrived. */
    get loading() { return msg("journey-ready-loading"); },
    /** The core knows no working shortcut: the voice and typing remain. */
    get none() { return msg("journey-ready-none"); },
    /** Above the sentence to try, said by the user. */
    get exampleLabel() { return msg("journey-ready-exampleLabel"); },
    /** The sentence the user says or types. */
    get example() { return msg("journey-ready-example"); },
    /**
     * The microphone step was passed without one « Jarvis » (ADR-0072
     * point 2): the step says so instead of hiding it.
     */
    get notTested() { return msg("journey-ready-notTested"); },
  },
} as const;
