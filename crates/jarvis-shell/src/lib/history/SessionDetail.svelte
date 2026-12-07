<script lang="ts">
  // A past conversation (mockup `Historique`): its first request as the
  // title, when and with which model, then each turn: the request in a
  // bubble, the actions done, the answer as text (never `{@html}`).
  // « Reprendre » continues it and « Supprimer » deletes it, after a
  // second press (JAR-157); « Exporter » waits for the human's decision on
  // its format, shown off with the reason.
  import { tick } from "svelte";
  import type { Session } from "../protocol/Session";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import type { SessionActions } from "./actions.svelte";
  import { whenLabel } from "./days";
  import type { SessionFailure, SessionReader } from "./session.svelte";
  import { actionsOf, endOf } from "./turns";

  let {
    reader,
    actions,
    nowMs,
    listed,
  }: {
    reader: SessionReader;
    actions: SessionActions;
    nowMs: number;
    /** Whether the list shows a conversation to choose; without one, the column stays empty. */
    listed: boolean;
  } = $props();

  const missingId = $props.id();

  function title(session: Session): string {
    return session.turns[0]?.input.text || texts.history.untitled;
  }

  function model(session: Session): string {
    return reader.isLocal(session.profile) ? texts.history.localModel : texts.history.namedModel(session.profile);
  }

  let cancelButton: HTMLButtonElement | undefined = $state();
  let deleteButton: HTMLButtonElement | undefined = $state();

  /** Asks again before deleting; the safe answer takes the focus. */
  async function askDelete(session: Session): Promise<void> {
    actions.askDelete(session.id);
    await tick();
    cancelButton?.focus();
  }

  let detail: HTMLDivElement | undefined = $state();

  /**
   * Deletes once confirmed. The focus goes back to « Supprimer » when the
   * core refused, else to the column, which shows the next conversation.
   */
  async function confirmDelete(): Promise<void> {
    const deleted = await actions.confirmDelete();
    await tick();
    (deleted ? detail : deleteButton)?.focus();
  }

  /** Keeps the conversation; the focus goes back to « Supprimer ». */
  async function cancelDelete(): Promise<void> {
    actions.cancelDelete();
    await tick();
    deleteButton?.focus();
  }

  const failures: Record<SessionFailure, string> = {
    unknown: texts.history.sessionUnknown,
    unavailable: texts.history.unavailable,
    failed: texts.history.sessionFailed,
  };
</script>

<div class="detail" aria-busy={reader.loading} tabindex="-1" bind:this={detail}>
  {#if reader.loading}
    <p class="note" role="status">{texts.history.sessionLoading}</p>
  {:else if reader.failure !== null}
    <p class="note" role="alert">{failures[reader.failure]}</p>
  {:else if reader.session !== null}
    {@const session = reader.session}
    <article aria-labelledby="{missingId}-title">
      <header>
        <h1 id="{missingId}-title" class="text-title">{title(session)}</h1>
        <p class="meta">{whenLabel(session.updatedAtMs, nowMs)}, {model(session)}</p>
      </header>
      {#each session.turns as turn (turn.id)}
        {@const actions = actionsOf(turn)}
        {@const end = endOf(turn)}
        <section class="turn">
          {#if turn.input.source === "notice"}
            <p class="notice"><span>{texts.history.notice}</span> {turn.input.text}</p>
          {:else}
            <p class="request">{turn.input.text}</p>
          {/if}
          {#if actions.length > 0}
            <ul class="actions" aria-label={texts.history.actionsLabel}>
              {#each actions as action (action.id)}
                <li>{action.text}{texts.history.action[action.outcome]}</li>
              {/each}
            </ul>
          {/if}
          {#if turn.output !== ""}
            <p class="answer">{turn.output}</p>
          {/if}
          {#if end !== null}
            <p class="end">{texts.history.end[end]}</p>
          {/if}
        </section>
      {/each}
    </article>
  {:else if listed}
    <p class="note">{texts.history.pick}</p>
  {/if}

  {#if reader.session !== null}
    {@const session = reader.session}
    <footer aria-busy={actions.busy}>
      {#if actions.confirming === session.id}
        <div class="confirm" role="group" aria-labelledby="{missingId}-confirm">
          <p id="{missingId}-confirm">{texts.history.deleteConfirm(session.turns.length)}</p>
          <div class="buttons">
            <Button variant="danger" disabled={actions.busy} onclick={() => void confirmDelete()}>
              {texts.history.deleteConfirmed}
            </Button>
            <Button bind:ref={cancelButton} disabled={actions.busy} onclick={() => void cancelDelete()}>
              {texts.history.cancel}
            </Button>
          </div>
        </div>
      {:else}
        <div class="buttons">
          <Button variant="primary" disabled={actions.busy} onclick={() => void actions.resume(session.id)}>
            {texts.history.resume}
          </Button>
          <Button disabled aria-describedby={missingId}>{texts.history.export}</Button>
          <Button
            variant="danger"
            bind:ref={deleteButton}
            disabled={actions.busy}
            onclick={() => void askDelete(session)}>{texts.history.delete}</Button
          >
        </div>
        <p id={missingId} class="missing">{texts.history.exportMissing}</p>
      {/if}
      {#if actions.failure !== null}
        <p class="failure" role="alert">{texts.history.actionFailed[actions.failure]}</p>
      {/if}
    </footer>
  {/if}
</div>

<style>
  .detail {
    min-height: 100%;
    outline: none;
    display: flex;
    flex-direction: column;
    gap: var(--space-24);
  }

  article {
    display: flex;
    flex-direction: column;
    gap: var(--space-24);
  }

  h1 {
    margin: 0;
    /* A long first request: two lines, then an ellipsis; the bubble has it whole. */
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .meta {
    margin: var(--space-6) 0 0;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .turn {
    display: flex;
    flex-direction: column;
    gap: var(--space-24);
  }

  .request {
    align-self: flex-end;
    max-width: 520px;
    margin: 0;
    padding: var(--space-14) var(--space-18);
    font-size: var(--text-body);
    line-height: var(--leading-body);
    white-space: pre-wrap;
    background: var(--color-surface-raised);
    border-radius: var(--radius);
  }

  .notice {
    margin: 0;
    font-size: var(--text-small);
    color: var(--color-text-soft);
  }

  .notice span {
    color: var(--color-text-muted);
  }

  .actions {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    margin: 0;
    padding: 0 0 0 var(--space-2);
    list-style: none;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .answer {
    max-width: 620px;
    margin: 0;
    font-size: var(--text-body);
    line-height: var(--leading-answer);
    white-space: pre-wrap;
  }

  .end {
    margin: 0;
    font-size: var(--text-small);
    color: var(--color-warning);
  }

  .note {
    margin: 0;
    font-size: var(--text-lead);
    color: var(--color-text-muted);
  }

  footer {
    margin-top: auto;
    display: flex;
    flex-direction: column;
    gap: var(--space-10);
  }

  .buttons {
    display: flex;
    gap: var(--space-8);
  }

  .missing {
    margin: 0;
    font-size: var(--text-caption);
    color: var(--color-text-muted);
  }

  .confirm {
    display: flex;
    flex-direction: column;
    gap: var(--space-10);
  }

  .confirm p {
    margin: 0;
    font-size: var(--text-body);
  }

  .failure {
    margin: 0;
    font-size: var(--text-small);
    color: var(--color-danger);
  }
</style>
