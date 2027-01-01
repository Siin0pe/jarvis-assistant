// What a conversation shows: the approval card, the answer and the keyboard
// entry. Part of `texts`.

import { msg } from "../language.svelte";

export const conversation = {
  approval: {
    /** The card's kicker (mockup 02). */
    get waiting() { return msg("conversation-approval-waiting"); },
    get run() { return msg("conversation-approval-run"); },
    get no() { return msg("conversation-approval-no"); },
    /** On a card that adds a connection a search found, in place of « Lancer ». */
    get addConnection() { return msg("conversation-approval-addConnection"); },
    /** On a card that adds another server than the service's (ADR-0238). */
    get addConnectionAnyway() { return msg("conversation-approval-addConnectionAnyway"); },
    get notNow() { return msg("conversation-approval-notNow"); },
    /** « Toujours », for the whole tool, as in « Fonctions » (ADR-0239). */
    get alwaysTool() { return msg("conversation-approval-alwaysTool"); },
    /** Before the folder a call acts in. */
    get folder() { return msg("conversation-approval-folder"); },
    /** ADR-0240's warning; the sources follow. */
    untrusted: (sources: string) => msg("conversation-approval-untrusted", { sources }),
    /** ADR-0239's note: a step acts on an identifier read in an earlier request. */
    get earlierId() { return msg("conversation-approval-earlierId"); },
    get voiceBoth() { return msg("conversation-approval-voiceBoth"); },
    get voiceNo() { return msg("conversation-approval-voiceNo"); },
    get keysRun() { return msg("conversation-approval-keysRun"); },
    get keysNo() { return msg("conversation-approval-keysNo"); },
    /** Shown when the core did not take the answer. */
    get refused() { return msg("conversation-approval-refused"); },
    /** Shown when the answer could not reach the core. */
    get unsent() { return msg("conversation-approval-unsent"); },
  },
  answer: {
    /** The answer's scrolling region, read by a screen reader. */
    get region() { return msg("conversation-answer-region"); },
    /** How the answer opens whole in a large panel, read by a screen reader. */
    get open() { return msg("conversation-answer-open"); },
    /** The link under the core once the model is down. */
    get chooseModel() { return msg("conversation-answer-chooseModel"); },
    /** The link under a long answer. */
    get readAll() { return msg("conversation-answer-readAll"); },
    /** The link under an answer that read pages of the web. */
    get seeSources() { return msg("conversation-answer-seeSources"); },
    /** The heading of the pages' column, in the answer's window. */
    get sources() { return msg("conversation-answer-sources"); },
    /** A source's number in the answer, read by a screen reader. */
    cite: (number: number, title: string) => msg("conversation-answer-cite", { number, title }),
    /** Under the pages: what left the computer. */
    get webNote() { return msg("conversation-answer-webNote"); },
    /** The request's scrolling region, read by a screen reader. */
    get request() { return msg("conversation-answer-request"); },
    /** The receipts under the answer, read by a screen reader. */
    get receipts() { return msg("conversation-answer-receipts"); },
    /** The receipts the answer's box has no room for (two at least), `alone` when it shows none. */
    otherReceipts: (others: number, notDone: number, alone: boolean) => {
      const actions = msg(alone ? "conversation-answer-receiptsAlone" : "conversation-answer-receiptsMore", { count: others });
      return notDone === 0 ? actions : msg("conversation-answer-receiptsNotDone", { actions, count: notDone });
    },
    /** A turn stopped before its end (`turn.ended` interrupted). */
    get interrupted() { return msg("conversation-answer-interrupted"); },
    /** A turn that failed without saying why. */
    get failed() { return msg("conversation-answer-failed"); },
    /** Shown on the settings or history while Jarvis answers. */
    get answering() { return msg("conversation-answer-answering"); },
    /** Shown on the settings or history once Jarvis finished answering. */
    get answered() { return msg("conversation-answer-answered"); },
    /** Opens the full screen to read the answer. */
    get show() { return msg("conversation-answer-show"); },
  },
  /** The microphone's buttons, by the keyboard entry. */
  microphone: {
    get cut() { return msg("conversation-microphone-cut"); },
    get open() { return msg("conversation-microphone-open"); },
    /** Click to speak, in hands-free mode. */
    get talk() { return msg("conversation-microphone-talk"); },
    /** Held to speak, in push to talk. */
    get hold() { return msg("conversation-microphone-hold"); },
    /** Shown when a click arrives without a held press, as from an accessibility tool. */
    get holdHint() { return msg("conversation-microphone-holdHint"); },
    /** Why the talk button is disabled. */
    get muted() { return msg("conversation-microphone-muted"); },
    get noDevice() { return msg("conversation-microphone-noDevice"); },
    get unavailable() { return msg("conversation-microphone-unavailable"); },
    get starting() { return msg("conversation-microphone-starting"); },
    get refused() { return msg("conversation-microphone-refused"); },
    get unreachable() { return msg("conversation-microphone-unreachable"); },
    /** Shown when `listen.wake` is refused or never reached the core. */
    get wakeRefused() { return msg("conversation-microphone-wakeRefused"); },
    get wakeUnreachable() { return msg("conversation-microphone-wakeUnreachable"); },
  },
  /** The files attached to a request. */
  files: {
    get attached() { return msg("conversation-files-attached"); },
    remove: (name: string) => msg("conversation-files-remove", { name }),
  },
  entry: {
    /** « + », read by a screen reader and shown under the pointer. */
    get attach() { return msg("conversation-entry-attach"); },
    get pasteFailed() { return msg("conversation-entry-pasteFailed"); },
    get pasteNothing() { return msg("conversation-entry-pasteNothing"); },
    get pasteFile() { return msg("conversation-entry-pasteFile"); },
    get saveFailed() { return msg("conversation-entry-saveFailed"); },
    get pickFailed() { return msg("conversation-entry-pickFailed"); },
    /** The field's name, read by a screen reader. */
    get label() { return msg("conversation-entry-label"); },
    get placeholder() { return msg("conversation-entry-placeholder"); },
    /** The field's placeholder, and the button's reason, while the model cannot answer. */
    get modelNotReady() { return msg("conversation-entry-modelNotReady"); },
    /** The field's placeholder while nobody would hear. */
    get noDevice() { return msg("conversation-entry-noDevice"); },
    get voiceUnavailable() { return msg("conversation-entry-voiceUnavailable"); },
    get send() { return msg("conversation-entry-send"); },
    /** Sends `conversation.suspend` while an answer runs or is spoken. */
    get stop() { return msg("conversation-entry-stop"); },
    /** The same command while Jarvis only listens. */
    get stopListening() { return msg("conversation-entry-stopListening"); },
    /** The core could not be reached. */
    get unreachable() { return msg("conversation-entry-unreachable"); },
    get modelUnavailable() { return msg("conversation-entry-modelUnavailable"); },
    get updateInstalling() { return msg("conversation-entry-updateInstalling"); },
    /** Another refusal of `turn.submit` or `turn.interrupt`. */
    get refused() { return msg("conversation-entry-refused"); },
  },
  /** Requests offered on the full screen at rest (JAR-544). */
  suggestions: {
    /** Names the row of suggestions for a screen reader. */
    get label() { return msg("conversation-suggestions-label"); },
  },
  /**
   * Jarvis's own voice, by the keyboard entry and in the orb's menu: « le
   * son », told apart from « Arrêter la voix », which stops one answer.
   */
  voiceOutput: {
    get cut() { return msg("conversation-voiceOutput-cut"); },
    get restore() { return msg("conversation-voiceOutput-restore"); },
    get refused() { return msg("conversation-voiceOutput-refused"); },
    get unreachable() { return msg("conversation-voiceOutput-unreachable"); },
  },
  popups: {
    /** The frame's close button, read by a screen reader (the glyph is ×). */
    get close() { return msg("conversation-popups-close"); },
  },
} as const;
