// The conversation open in the history (JAR-156), read by `history.get`,
// and whether its model ran on this computer, read from `profile.list`.
// Opening another conversation drops the late answer of the previous one.

import type { Send } from "../bridge/send";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { ModelProfile } from "../protocol/ModelProfile";
import type { Session } from "../protocol/Session";
import type { SessionId } from "../protocol/SessionId";

/** Why the conversation could not be shown. */
export type SessionFailure =
  /** The core has no such session any more (`unknown_session`). */
  | "unknown"
  /** The core cannot read its store (`history_unavailable`). */
  | "unavailable"
  /** Any other refusal, or no core to ask. */
  | "failed";

/** Why the core refused a command about one conversation, or `"failed"` for any other refusal. */
export function failureOf(outcome: CommandOutcome): SessionFailure {
  if (outcome.status === "rejected" && outcome.error.code === "unknown_session") return "unknown";
  if (outcome.status === "rejected" && outcome.error.code === "history_unavailable") return "unavailable";
  return "failed";
}

/** The conversation open, and the profiles that tell where its model ran. */
export class SessionReader {
  /** The conversation asked for; `null` before the first. */
  selected: SessionId | null = $state(null);
  /** The conversation read; `null` while it loads or when it could not be. Only read. */
  session: Session | null = $state.raw(null);
  loading = $state(false);
  failure: SessionFailure | null = $state(null);
  /** The profiles Jarvis knows; `null` until read, or when they could not be. */
  profiles: ModelProfile[] | null = $state.raw(null);
  #opened = 0;

  constructor(private readonly send: Send) {}

  /** Reads the conversation `id` and shows it. */
  async open(id: SessionId): Promise<void> {
    const opened = ++this.#opened;
    this.selected = id;
    this.session = null;
    this.failure = null;
    this.loading = true;
    let session: Session | SessionFailure;
    try {
      const outcome = await this.send({ type: "history.get", sessionId: id });
      session = outcome.status === "session" ? outcome.session : failureOf(outcome);
    } catch (e: unknown) {
      console.error("history.get did not reach the core", e);
      session = "failed";
    }
    if (opened !== this.#opened) return;
    this.loading = false;
    if (typeof session === "string") this.failure = session;
    else this.session = session;
  }

  /** Shows no conversation: the one shown was deleted, and none is left. */
  clear(): void {
    ++this.#opened;
    this.selected = null;
    this.session = null;
    this.failure = null;
    this.loading = false;
  }

  /** Reads the profiles once; without them a model is named, not placed. */
  async loadProfiles(): Promise<void> {
    try {
      const outcome = await this.send({ type: "profile.list" });
      if (outcome.status === "profiles") this.profiles = outcome.profiles;
    } catch (e: unknown) {
      console.error("profile.list did not reach the core", e);
    }
  }

  /**
   * Whether the profile `name` is marked local; `false` when Jarvis does not
   * know it (removed since, or the profiles unread): it is then named.
   */
  isLocal(name: string): boolean {
    return this.profiles?.find((p) => p.name === name)?.local ?? false;
  }
}
