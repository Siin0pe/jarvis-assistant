// What can be done to the conversation open in the history (JAR-157):
// continue it (`history.resume`) or delete it (`history.delete`), the
// delete asked for again first. The core decides; this only sends the
// command and says how it went. Export waits for the human's decision on
// its format (JAR-157): its button stays off.

import type { Send } from "../bridge/send";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { SessionId } from "../protocol/SessionId";
import type { SessionFailure } from "./session.svelte";

/** Why the core refused, or could not be asked. */
function failureOf(outcome: CommandOutcome): SessionFailure | null {
  if (outcome.status === "accepted") return null;
  if (outcome.status === "rejected" && outcome.error.code === "unknown_session") return "unknown";
  if (outcome.status === "rejected" && outcome.error.code === "history_unavailable") return "unavailable";
  return "failed";
}

/** The actions on one conversation, and what happens once each is done. */
export class SessionActions {
  /** The conversation whose delete waits for the user's « Supprimer définitivement ». */
  confirming: SessionId | null = $state(null);
  /** A command is on its way: the buttons wait. */
  busy = $state(false);
  /** Why the last action failed; `null` when it did not. */
  failure: SessionFailure | null = $state(null);

  constructor(
    private readonly send: Send,
    private readonly done: {
      /** The core continues `id`: the full screen shows it. */
      resumed: (id: SessionId) => void;
      /** The core deleted `id`: it leaves the list. */
      deleted: (id: SessionId) => void;
    },
  ) {}

  /** Continues the conversation `id`. */
  async resume(id: SessionId): Promise<void> {
    if (await this.#run({ type: "history.resume", sessionId: id })) this.done.resumed(id);
  }

  /** Asks the user to confirm the delete of `id`. */
  askDelete(id: SessionId): void {
    this.failure = null;
    this.confirming = id;
  }

  /** Keeps the conversation. */
  cancelDelete(): void {
    this.confirming = null;
  }

  /** Deletes the conversation whose delete the user confirmed. */
  async confirmDelete(): Promise<void> {
    const id = this.confirming;
    if (id === null) return;
    const deleted = await this.#run({ type: "history.delete", sessionId: id });
    this.confirming = null;
    if (deleted) this.done.deleted(id);
  }

  /** Another conversation is open: what was asked about the last one is dropped. */
  reset(): void {
    this.confirming = null;
    this.failure = null;
  }

  async #run(command: { type: "history.resume" | "history.delete"; sessionId: SessionId }): Promise<boolean> {
    if (this.busy) return false;
    this.busy = true;
    this.failure = null;
    let failure: SessionFailure | null;
    try {
      failure = failureOf(await this.send(command));
    } catch (e: unknown) {
      console.error(`${command.type} did not reach the core`, e);
      failure = "failed";
    }
    this.busy = false;
    this.failure = failure;
    return failure === null;
  }
}
