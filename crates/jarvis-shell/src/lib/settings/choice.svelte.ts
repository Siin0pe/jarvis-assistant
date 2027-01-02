// What a `ChoiceRow` shows and what a settings choice does: the field a row
// changes, its words, and the optimistic change shared by the HUD's settings.

import type { Send } from "../bridge/send";
import type { CommandError } from "../protocol/CommandError";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { CoreSettings } from "../protocol/CoreSettings";
import type { Sentence } from "../texts";
import { newest } from "./revision";

/** The settings a closed choice row may change. */
export type ChoiceField = "screenReading" | "graphics" | "contextSize" | "recognitionModel";

/** The words of one row, from `texts`. */
export interface ChoiceWords<Value extends string> {
  title: string;
  choices: Record<Value, { title: string; help: string }>;
  /** Applies the choice moved with the keys of a closed list. */
  apply: string;
  conflict: string;
  other: string;
  unreachable: string;
}

/**
 * The words of a refused change, read where they are shown: a sentence for a
 * conflict and one for any other refusal, or a sentence per error.
 */
export type RefusedWords = { readonly unreachable: string } & (
  | { readonly conflict: string; readonly other: string }
  | { readonly refusal: (error: CommandError) => string }
);

/**
 * One choice of the core's settings, sent whole with `settings.update` at
 * the revision read last, shown until the core reports a newer revision, and
 * read again after it; a refusal leaves what the core holds. A change asked
 * while another is on its way follows it, at the revision the first one made.
 */
export class SettingChoice<Field extends string, Change> {
  #read: CoreSettings | null = $state(null);
  /** The settings sent and accepted, shown until the core reports a newer revision. */
  #asked: { settings: CoreSettings; revision: number } | null = $state(null);
  #pending: { field: Field; change: Change; finish: (refusal: Sentence | null) => void }[] = [];
  #draining = false;

  get #core(): CoreSettings | null {
    return newest(this.#read, this.followed());
  }

  /** The settings to show; `null` until they are known. */
  readonly shown: CoreSettings | null = $derived.by(() => {
    if (this.#core === null) return null;
    const asked = this.#asked;
    return asked !== null && this.#core.revision <= asked.revision ? asked.settings : this.#core;
  });

  /** Whether a change is on its way. */
  busy = $state(false);
  /** Whether the settings could not be read. */
  failed = $state(false);
  /** How many changes were not taken; a control is drawn again at each one. */
  refusals = $state(0);
  #problem: { field: Field; text: Sentence } | null = $state(null);

  /** Why the last change was not taken, and the row it was made on. */
  get problem(): { field: Field; text: string } | null {
    const problem = this.#problem;
    return problem === null ? null : { field: problem.field, text: problem.text() };
  }

  /** Drops the last refusal, when the screen moved past what asked for it. */
  clearProblem(): void {
    this.#problem = null;
  }

  constructor(
    private readonly send: Send,
    private readonly followed: () => CoreSettings | null,
    private readonly merge: (shown: CoreSettings, change: Change) => CoreSettings,
    private readonly words: RefusedWords,
    private readonly accepted?: () => void,
  ) {}

  /** Reads the settings; a failure is told only while none are known. */
  async load(): Promise<void> {
    this.failed = false;
    try {
      const outcome = await this.send({ type: "settings.get" });
      if (outcome.status === "settings") this.#read = outcome.settings;
    } catch (e: unknown) {
      console.warn("the settings could not be read", e);
    }
    this.failed = this.#core === null;
  }

  /**
   * Sends `change`, made on the row of `field`; changes close together follow
   * one another. Answers why this change was not taken, or `null`. A change
   * queued behind another keeps that one's refusal shown.
   */
  choose(field: Field, change: Change): Promise<Sentence | null> {
    if (!this.#draining) this.#problem = null;
    this.busy = true;
    return new Promise((finish) => {
      this.#pending.push({ field, change, finish });
      if (!this.#draining) void this.#drain();
    });
  }

  async #drain(): Promise<void> {
    this.#draining = true;
    try {
      while (this.#pending.length > 0) {
        const next = this.#pending.shift();
        if (next === undefined) break;
        let refusal: Sentence | null = null;
        try {
          refusal = await this.#sendOne(next.field, next.change);
        } finally {
          next.finish(refusal);
        }
      }
    } finally {
      this.#draining = false;
      this.busy = false;
    }
  }

  async #sendOne(field: Field, change: Change): Promise<Sentence | null> {
    const [core, shown] = [this.#core, this.shown];
    if (core === null || shown === null) return null;
    const settings = this.merge(shown, change);
    let outcome: CommandOutcome | null = null;
    try {
      outcome = await this.send({ type: "settings.update", settings });
    } catch {
      // Said below on the row.
    }
    if (outcome?.status === "accepted") {
      this.#asked = { settings, revision: core.revision };
      this.accepted?.();
      await this.load();
      return null;
    }
    const error: CommandError | null =
      outcome === null
        ? null
        : outcome.status === "rejected"
          ? outcome.error
          : { code: "unavailable", command: "settings.update" };
    const text = () => this.#refusedText(error);
    this.#problem = { field, text };
    this.refusals += 1;
    if (error?.code === "conflict") await this.load();
    return text;
  }

  /** The sentence of a refusal; `null` is a core out of reach. */
  #refusedText(error: CommandError | null): string {
    const words = this.words;
    if (error === null) return words.unreachable;
    if ("refusal" in words) return words.refusal(error);
    return error.code === "conflict" ? words.conflict : words.other;
  }
}
