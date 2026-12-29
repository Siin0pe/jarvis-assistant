// What a conversation shows: the approval card, the answer, the keyboard
// entry, and the popups a plugin shows. Part of `texts`.

import { msg } from "../language.svelte";
import type { CatalogueId } from "../protocol/CatalogueId";
import type { DiffLine } from "../protocol/DiffLine";
import type { LookMode } from "../protocol/LookMode";
import { PRIVACY } from "./privacy";

export const conversation = {
  approval: {
    /** The card's kicker (mockup 02). */
    get waiting() { return msg("conversation-approval-waiting"); },
    get run() { return msg("conversation-approval-run"); },
    get no() { return msg("conversation-approval-no"); },
    /** On a card that adds a connection a search found, in place of « Lancer ». */
    get addConnection() { return msg("conversation-approval-addConnection"); },
    /** On a card that adds another server than the service's (ADR-0178). */
    get addConnectionAnyway() { return msg("conversation-approval-addConnectionAnyway"); },
    /** On a card that links an account (ADR-0134), in place of « Lancer » and « Non ». */
    link: {
      get gmail() { return msg("conversation-approval-link-gmail"); },
      get google_calendar() { return msg("conversation-approval-link-google_calendar"); },
      get google_drive() { return msg("conversation-approval-link-google_drive"); },
      get google_sheets() { return msg("conversation-approval-link-google_sheets"); },
      get google_docs() { return msg("conversation-approval-link-google_docs"); },
      get google_slides() { return msg("conversation-approval-link-google_slides"); },
      get outlook() { return msg("conversation-approval-link-outlook"); },
    } satisfies Record<CatalogueId, string>,
    get notNow() { return msg("conversation-approval-notNow"); },
    /** « Toujours », for the whole tool, as in « Fonctions » (ADR-0084). */
    get alwaysTool() { return msg("conversation-approval-alwaysTool"); },
    /** Before the folder a call acts in. */
    get folder() { return msg("conversation-approval-folder"); },
    /** ADR-0030's warning; the sources follow. */
    untrusted: (sources: string) => msg("conversation-approval-untrusted", { sources }),
    /** ADR-0184's note: a step acts on an identifier read in an earlier request. */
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
  /** The recent exchanges shown on the right of the full screen (JAR-571). */
  exchanges: {
    /** The region's name and the focusable handle that recalls the list. */
    get title() { return msg("conversation-exchanges-title"); },
    /** Opens the full history screen from the recent exchanges zone. */
    get allHistory() { return msg("conversation-exchanges-allHistory"); },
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
    /** The button that opens the field. */
    get open() { return msg("conversation-entry-open"); },
    /** « + », read by a screen reader and shown under the pointer. */
    get attach() { return msg("conversation-entry-attach"); },
    get paste() { return msg("conversation-entry-paste"); },
    get pasteFailed() { return msg("conversation-entry-pasteFailed"); },
    get pasteNothing() { return msg("conversation-entry-pasteNothing"); },
    get pasteFile() { return msg("conversation-entry-pasteFile"); },
    get saveFailed() { return msg("conversation-entry-saveFailed"); },
    get pickFailed() { return msg("conversation-entry-pickFailed"); },
    /** The field's name, read by a screen reader. */
    get label() { return msg("conversation-entry-label"); },
    get placeholder() { return msg("conversation-entry-placeholder"); },
    get send() { return msg("conversation-entry-send"); },
    /** Sends `conversation.suspend` while an answer runs or is spoken. */
    get stop() { return msg("conversation-entry-stop"); },
    /** The same command while Jarvis only listens. */
    get pause() { return msg("shared-pauseListening"); },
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
    /** Connected accounts, named by the tool their server lists. */
    accounts: {
      get list_events() { return msg("conversation-suggestions-accounts-list_events"); },
      get search_threads() { return msg("conversation-suggestions-accounts-search_threads"); },
    },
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
    /** The privacy line, by the note the plugin picked. */
    privacy: PRIVACY,
    /** Shown on a popup whose command the core refused. */
    get refused() { return msg("conversation-popups-refused"); },
    /** Shown on a popup whose command never reached the core. */
    get unreachable() { return msg("shared-unreachable"); },
    web: {
      get sources() { return msg("conversation-popups-web-sources"); },
      /** Under « Sources »: what was sent to the search service. */
      query: (query: string) => msg("conversation-popups-web-query", { query }),
      /** A citation's name for a screen reader: « Source 1 : Brave Search API… ». */
      cite: (number: number, title: string) => msg("conversation-popups-web-cite", { number: String(number), title }),
      /** A source whose address is not a web page: shown, not linked. */
      get noLink() { return msg("conversation-popups-web-noLink"); },
      /** The answer cites a source the list does not have. */
      unknownCite: (number: number) => msg("conversation-popups-web-unknownCite", { number: String(number) }),
      /** What leaves the computer for a web search: the query only. */
      privacy: PRIVACY.only_query_sent,
    },
    /** « Regarder l'écran » (`PopupEcran`). */
    screen: {
      /** The card's heading before the plugin sends the question. */
      get title() { return msg("conversation-popups-screen-title"); },
      modes: {
        get zone() { return msg("conversation-popups-screen-modes-zone"); },
        get window() { return msg("conversation-popups-screen-modes-window"); },
        get screen() { return msg("conversation-popups-screen-modes-screen"); },
      } satisfies Record<LookMode, string>,
      /** The card while the plugin has not sent its answer. */
      get lookingArea() { return msg("conversation-popups-screen-lookingArea"); },
    },
    /** « Fichier modifié » (`PopupFichier`). */
    file: {
      title: (file: string) => msg("conversation-popups-file-title", { file }),
      /** Where and when: « Dans ~/projets/api, il y a quelques secondes ». */
      subtitle: (folder: string, since: string) => msg("conversation-popups-file-subtitle", { folder, since }),
      since: {
        get seconds() { return msg("conversation-popups-file-since-seconds"); },
        get minute() { return msg("conversation-popups-file-since-minute"); },
        minutes: (n: number) => msg("conversation-popups-file-since-minutes", { count: n }),
        get hour() { return msg("conversation-popups-file-since-hour"); },
        hours: (n: number) => msg("conversation-popups-file-since-hours", { count: n }),
      },
      /** The diff, read by a screen reader. */
      get diff() { return msg("conversation-popups-file-diff"); },
      /** Each line's kind, read by a screen reader (the colors and the sign show it). */
      kinds: {
        get kept() { return msg("conversation-popups-file-kinds-kept"); },
        get removed() { return msg("conversation-popups-file-kinds-removed"); },
        get added() { return msg("conversation-popups-file-kinds-added"); },
      } satisfies Record<DiffLine["kind"], string>,
      line: (n: number) => msg("conversation-popups-file-line", { line: String(n) }),
      get undo() { return msg("conversation-popups-file-undo"); },
      get undone() { return msg("conversation-popups-file-undone"); },
      get open() { return msg("conversation-popups-file-open"); },
    },
    /** The Office surfaces. */
    office: {
      changes: (count: number, document: string) => msg("conversation-popups-office-changes", { count, document }),
      get tracked() { return msg("conversation-popups-office-tracked"); },
      get list() { return msg("conversation-popups-office-list"); },
      get acceptAll() { return msg("conversation-popups-office-acceptAll"); },
      showIn: (app: string) => msg("conversation-popups-office-showIn", { app }),
      /** A button whose surface does not name its application. */
      get open() { return msg("conversation-popups-office-open"); },
      get cancel() { return msg("conversation-popups-office-cancel"); },
      slideAdded: (slide: number, document: string) => msg("conversation-popups-office-slideAdded", { slide: String(slide), document }),
    },
  },
} as const;
