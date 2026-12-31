// What can be done to the conversation open in the history:
// continue it (`history.resume`) or delete it (`history.delete`), the
// delete asked for again first. The core decides; this only sends the
// command and says how it went.

import type { Send } from "../bridge/send";
import type { SessionId } from "../protocol/SessionId";
import { failureOf, type SessionFailure } from "./session.svelte";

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
      /** The core continues `id`: the user goes back to the full screen. */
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
    if (this.busy) return;
    this.failure = null;
    this.confirming = id;
  }

  /** Keeps the conversation. */
  cancelDelete(): void {
    if (this.busy) return;
    this.confirming = null;
  }

  /**
   * Deletes the conversation whose delete the user confirmed. One the core
   * does not know (deleted from another window) leaves the list too.
   * Returns whether it left.
   */
  async confirmDelete(): Promise<boolean> {
    if (this.busy) return false;
    const id = this.confirming;
    if (id === null) return false;
    const deleted = await this.#run({ type: "history.delete", sessionId: id });
    this.confirming = null;
    // A conversation the core no longer has is gone all the same.
    if (deleted || this.failure === "unknown") {
      this.failure = null;
      this.done.deleted(id);
      return true;
    }
    return false;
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
      const outcome = await this.send(command);
      failure = outcome.status === "accepted" ? null : failureOf(outcome);
    } catch (e: unknown) {
      console.error(`${command.type} did not reach the core`, e);
      failure = "failed";
    }
    this.busy = false;
    this.failure = failure;
    return failure === null;
  }
}
