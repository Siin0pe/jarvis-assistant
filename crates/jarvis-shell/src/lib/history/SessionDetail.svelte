<script lang="ts">
  // A past conversation (mockup `Historique`): its first request as the
  // title, when, then each turn: the request in a
  // bubble, the actions done, the answer as text, its Markdown marks hidden
  // as in the full screen (JAR-317), never `{@html}`. Each message has its
  // time, and a conversation of several days names each of them.
  // « Reprendre » continues it and « Supprimer » deletes it, after a
  // second press.
  import { tick } from "svelte";
  import type { Lang } from "../protocol/Lang";
  import type { Session } from "../protocol/Session";
  import { shownText } from "../stores/answer";
  import { texts } from "../texts";
  import { fileName } from "../file-name";
  import { filesOf } from "../fullscreen/answer/request";
  import Button from "../ui/Button.svelte";
  import FileChips from "../ui/FileChips.svelte";
  import ReceiptLine from "../ui/ReceiptLine.svelte";
  import type { SessionActions } from "./actions.svelte";
  import { groupByDay, timeLabel, whenLabel } from "./days";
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

  const detailId = $props.id();

  /** The first request in its turn's language, else file names or the HUD's words, in the page's. */
  function title(session: Session): { text: string; lang?: Lang } {
    const first = session.turns[0];
    if (first === undefined) return { text: texts.history.untitled };
    if (first.input.text !== "") return { text: first.input.text, lang: first.lang };
    return { text: filesOf(first.input).map(fileName).join(", ") || texts.history.untitled };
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
    if (actions.busy) return;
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

  const failures: Record<SessionFailure, string> = $derived({
    unknown: texts.history.sessionUnknown,
    unavailable: texts.history.unavailable,
    failed: texts.history.sessionFailed,
  });
</script>

{#snippet timeOf(ms: number)}
  <time datetime={new Date(ms).toISOString()}>{timeLabel(ms)}</time>
{/snippet}

<div class="detail" aria-busy={reader.loading} tabindex="-1" bind:this={detail}>
  {#if reader.loading}
    <p class="note" role="status">{texts.history.sessionLoading}</p>
  {:else if reader.failure !== null}
    <p class="note" role="alert">{failures[reader.failure]}</p>
  {:else if reader.session !== null}
    {@const session = reader.session}
    {@const days = groupByDay(session.turns, (turn) => turn.startedAtMs, nowMs)}
    <article aria-labelledby="{detailId}-title">
      <header>
        <h1 id="{detailId}-title" class="text-title" lang={title(session).lang}>{title(session).text}</h1>
        <p class="meta">{whenLabel(session.updatedAtMs, nowMs)}</p>
      </header>
      {#each days as day (day.key)}
        {#if days.length > 1}
          <h2>{day.label}</h2>
        {/if}
        {#each day.items as turn (turn.id)}
          {@const actions = actionsOf(turn)}
          {@const end = endOf(turn)}
          {@const files = filesOf(turn.input)}
          <section class="turn">
            {#if turn.input.source === "notice"}
              <div class="message">
                <p class="notice"><span>{texts.history.notice}</span> <span class="said" lang={turn.lang}>{turn.input.text}</span></p>
                {@render timeOf(turn.startedAtMs)}
              </div>
            {:else}
              <div class="message asked">
                {#if turn.input.text !== ""}
                  <p class="request" lang={turn.lang}>{turn.input.text}</p>
                {/if}
                {#if files.length > 0}
                  <div class="files"><FileChips paths={files} /></div>
                {/if}
                {@render timeOf(turn.startedAtMs)}
              </div>
            {/if}
            {#if actions.length > 0}
              <ul class="actions" aria-label={texts.history.actionsLabel}>
                {#each actions as action (action.id)}
                  <li class:receipt={action.receipt}>
                    {#if action.receipt}<ReceiptLine
                        text={action.text}
                        lang={action.lang}
                        outcome={action.outcome}
                      />{:else}<span lang={action.lang}>{action.text}</span>{texts.history.action[action.outcome]}{/if}
                  </li>
                {/each}
              </ul>
            {/if}
            {#if turn.output !== ""}
              <div class="message">
                <p class="answer" lang={turn.lang}>{shownText(turn.output)}</p>
                {#if turn.endedAtMs !== null}
                  {@render timeOf(turn.endedAtMs)}
                {/if}
              </div>
            {/if}
            {#if end !== null}
              <p class="end">{texts.history.end[end]}</p>
            {/if}
          </section>
        {/each}
      {/each}
    </article>
  {:else if listed}
    <p class="note">{texts.history.pick}</p>
  {/if}

  {#if reader.session !== null}
    {@const session = reader.session}
    <footer aria-busy={actions.busy}>
      {#if actions.confirming === session.id}
        <div class="confirm" role="group" aria-labelledby="{detailId}-confirm">
          <p id="{detailId}-confirm">{texts.history.deleteConfirm(session.turns.length)}</p>
          <div class="buttons">
            <Button variant="danger" aria-disabled={actions.busy} onclick={() => void confirmDelete()}>
              {texts.history.deleteConfirmed}
            </Button>
            <Button bind:ref={cancelButton} aria-disabled={actions.busy} onclick={() => void cancelDelete()}>
              {texts.history.cancel}
            </Button>
          </div>
        </div>
      {:else}
        <div class="buttons">
          <Button variant="primary" aria-disabled={actions.busy} onclick={() => void actions.resume(session.id)}>
            {texts.history.resume}
          </Button>
          <Button
            variant="danger"
            bind:ref={deleteButton}
            aria-disabled={actions.busy}
            onclick={() => void askDelete(session)}>{texts.history.delete}</Button
          >
        </div>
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
    margin: var(--space-4) 0 0;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .turn {
    display: flex;
    flex-direction: column;
    gap: var(--space-24);
  }

  h2 {
    margin: 0;
    font-size: var(--text-small);
    font-weight: inherit;
    text-align: center;
    color: var(--color-text-muted);
  }

  .message {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-4);
  }

  .asked {
    align-items: flex-end;
  }

  time {
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .request {
    max-width: 520px;
    margin: 0;
    padding: var(--space-12) var(--space-16);
    font-size: var(--text-body);
    line-height: var(--leading-body);
    white-space: pre-wrap;
    background: var(--color-surface-raised);
    border-radius: var(--radius);
  }

  /* Between the bubble it belongs to and its time. */
  .files {
    max-width: 520px;
  }

  .notice {
    margin: 0;
    font-size: var(--text-small);
    color: var(--color-text-soft);
  }

  .notice span:not(.said) {
    color: var(--color-text-muted);
  }

  .actions {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    margin: 0;
    padding: 0 0 0 var(--space-4);
    list-style: none;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  /* What was changed reads before what was only looked at. */
  .actions .receipt {
    color: var(--color-text-soft);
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
    font-size: var(--text-body);
    color: var(--color-text-muted);
  }

  footer {
    margin-top: auto;
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }

  .buttons {
    display: flex;
    gap: var(--space-8);
  }

  .confirm {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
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
