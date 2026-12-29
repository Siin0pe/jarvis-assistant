// The history's words, its days and its actions. Part of `texts`.

import { msg } from "../language.svelte";
import type { SessionFailure } from "../history/session.svelte";
import type { ActionOutcome, TurnEnd } from "./vocabulary";

export const history = {
  history: {
    get search() { return msg("past-history-search"); },
    /** What the search covers: `history.list`'s preview, nothing more. */
    get searchPlaceholder() { return msg("past-history-searchPlaceholder"); },
    get today() { return msg("past-history-today"); },
    get yesterday() { return msg("past-history-yesterday"); },
    /** A day of the month as French writes it: « 1er », then « 2 ». */
    dayOfMonth: (day: string) => msg("past-history-dayOfMonth", { day: Number(day) }),
    /** A time of day, from `Intl`'s hour and minute: « 9 h 42 ». */
    time: (hour: string, minute: string) => msg("past-history-time", { hour, minute }),
    /** When a conversation happened: « Aujourd'hui à 9 h 42 ». */
    when: (day: string, time: string) => msg("past-history-when", { day, time }),
    get loading() { return msg("past-history-loading"); },
    get loadingMore() { return msg("past-history-loadingMore"); },
    get empty() { return msg("past-history-empty"); },
    noMatch: (query: string) => msg("past-history-noMatch", { query }),
    get unavailable() { return msg("past-history-unavailable"); },
    get failed() { return msg("past-history-failed"); },
    get moreFailed() { return msg("past-history-moreFailed"); },
    get retry() { return msg("past-history-retry"); },
    get sessionLoading() { return msg("past-history-sessionLoading"); },
    get sessionUnknown() { return msg("past-history-sessionUnknown"); },
    get sessionFailed() { return msg("past-history-sessionFailed"); },
    /** Shown beside the list when no conversation is open. */
    get pick() { return msg("past-history-pick"); },
    /** The heading of a conversation whose first request is empty. */
    get untitled() { return msg("past-history-untitled"); },
    /** A call whose tool has neither summary nor label: never its raw arguments nor its identifier. */
    get tool() { return msg("past-history-tool"); },
    action: {
      done: "",
      get agreed() { return msg("past-history-action-agreed"); },
      get refused() { return msg("past-history-action-refused"); },
      // A tool that did not answer in time may have acted: never « non effectué ».
      get failed() { return msg("past-history-action-failed"); },
      get pending() { return msg("past-history-action-pending"); },
    } satisfies Record<ActionOutcome, string>,
    /** How an action ended, before its words: where a long text may be cut. */
    actionFirst: {
      done: "",
      agreed: "",
      get refused() { return msg("past-history-actionFirst-refused"); },
      get failed() { return msg("past-history-actionFirst-failed"); },
      get pending() { return msg("past-history-actionFirst-pending"); },
    } satisfies Record<ActionOutcome, string>,
    get actionsLabel() { return msg("past-history-actionsLabel"); },
    end: {
      get interrupted() { return msg("past-history-end-interrupted"); },
      get failed() { return msg("past-history-end-failed"); },
      get running() { return msg("past-history-end-running"); },
    } satisfies Record<TurnEnd, string>,
    /** A notice Jarvis or a plugin said, recorded as the turn's input. */
    get notice() { return msg("past-history-notice"); },
    get resume() { return msg("past-history-resume"); },
    get delete() { return msg("past-history-delete"); },
    /** Asked before a conversation is deleted, with its number of exchanges. */
    deleteConfirm: (turns: number) => msg("past-history-deleteConfirm", { count: turns }),
    get deleteConfirmed() { return msg("past-history-deleteConfirmed"); },
    get cancel() { return msg("past-history-cancel"); },
    /** Why an action on the conversation failed. */
    actionFailed: {
      get unknown() { return msg("past-history-actionFailed-unknown"); },
      get unavailable() { return msg("past-history-actionFailed-unavailable"); },
      get failed() { return msg("past-history-actionFailed-failed"); },
    } satisfies Record<SessionFailure, string>,
  },
} as const;
