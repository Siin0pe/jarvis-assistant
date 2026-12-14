<script lang="ts">
  // The first journey on the real core: type a request, read the
  // answer as it streams, interrupt it, answer the « Je continue ? » card by
  // its buttons or by typing « oui » or « non ». Everything shown comes from
  // the core's events; every action is a command (ADR-0005).
  import type { Command } from "../protocol/Command";
  import type { UserDecision } from "../protocol/UserDecision";
  import type { HudStore } from "../stores/hud.svelte";
  import { journeyTexts as t } from "../texts";
  import { quoted } from "../approval/card";
  import { decideCommand, interruptCommand, modelNotice, refusal, submitCommand } from "./journey";
  import type { Send } from "./send";

  let { store, send }: { store: HudStore; send: Send } = $props();

  const turn = $derived(store.state.turn);
  const card = $derived(turn?.permission ?? null);
  const untrusted = $derived(card?.plan.untrustedSources ?? []);
  const interrupt = $derived(interruptCommand(turn));
  const notice = $derived(modelNotice(store.state.model));

  let text = $state("");
  let sending = $state(false);
  let deciding = $state(false);
  let problem: string | null = $state(null);

  /** Sends `command`, and says why if the core refused it. */
  async function run(command: Command | null): Promise<boolean> {
    if (command === null) return false;
    problem = null;
    try {
      problem = refusal(await send(command));
    } catch (e: unknown) {
      problem = `${t.unreachable} ${e instanceof Error ? e.message : String(e)}`;
    }
    return problem === null;
  }

  async function submit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (sending) return;
    sending = true;
    const sent = text;
    // The field keeps a refused request, to send it again, and what was
    // typed while the request went.
    if ((await run(submitCommand(sent))) && text === sent) text = "";
    sending = false;
  }

  /** Answers the card once: a second click would find it closed. */
  async function decide(decision: UserDecision): Promise<void> {
    if (deciding) return;
    deciding = true;
    await run(decideCommand(turn, decision));
    deciding = false;
  }
</script>

<section class="journey" aria-labelledby="journey-title">
  <h2 id="journey-title">{t.title}</h2>
  <form onsubmit={submit}>
    <label for="request">{t.field}</label>
    <div class="row">
      <input
        id="request"
        name="request"
        autocomplete="off"
        placeholder={t.placeholder}
        bind:value={text}
      />
      <button type="submit" disabled={sending || text.trim() === ""}>
        {sending ? t.sending : t.send}
      </button>
      <button type="button" class="stop" disabled={interrupt === null} onclick={() => run(interrupt)}>
        {t.interrupt}
      </button>
    </div>
  </form>

  <div aria-live="polite">
    {#if problem !== null}
      <p class="refused" role="alert">{problem}</p>
    {:else if notice !== null}
      <p class="model">{notice}</p>
    {/if}
  </div>

  {#if card !== null}
    <div class="card" role="group" aria-labelledby="card-title">
      <h3 id="card-title">{t.card}</h3>
      <p>{card.plan.announcement}</p>
      {#if untrusted.length > 0}
        <p class="untrusted">{t.untrusted} {quoted(untrusted)}</p>
      {/if}
      <div class="row">
        <button type="button" disabled={deciding} onclick={() => decide("allow_once")}>{t.yes}</button>
        <button type="button" disabled={deciding} onclick={() => decide("deny")}>{t.no}</button>
      </div>
      <p class="hint">
        {card.spokenYes ? t.cardHint : t.cardHintOnScreen}
      </p>
    </div>
  {/if}

  <section class="answer" aria-labelledby="answer-title" aria-live="polite">
    <h3 id="answer-title">{t.answer}</h3>
    {#if turn === null}
      <p class="muted">{t.noAnswer}</p>
    {:else}
      {#if turn.input.source === "text"}
        <p class="asked">« {turn.input.text} »</p>
      {/if}
      <p class="text">{turn.text || (turn.status === "running" ? t.thinking : "")}</p>
      {#if turn.decision !== null && card === null}
        <p class="muted">{turn.decision === "deny" ? t.denied : t.allowed}</p>
      {/if}
      {#if turn.status === "interrupted"}
        <p class="muted">{t.interrupted}</p>
      {:else if turn.status === "failed"}
        <p class="refused">{t.failed} {turn.error ?? ""}</p>
      {/if}
    {/if}
  </section>
</section>

<style>
  .journey {
    display: grid;
    gap: 0.75rem;
    margin: 1rem 0;
  }
  h2,
  h3 {
    margin: 0;
    font-size: 1rem;
  }
  label {
    display: block;
    margin-bottom: 0.35rem;
    color: #9fc3d1;
  }
  .row {
    display: flex;
    gap: 0.5rem;
  }
  input {
    flex: 1;
    padding: 0.5rem 0.75rem;
    border: 1px solid #2c4a56;
    border-radius: 6px;
    background: #071014;
    color: #d8eef6;
    font: inherit;
  }
  button {
    padding: 0.5rem 0.9rem;
    border: 1px solid #3f6d7e;
    border-radius: 6px;
    background: #12323d;
    color: #e6f6fc;
    font: inherit;
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.55;
    cursor: default;
  }
  button.stop:not(:disabled) {
    border-color: #b85c4c;
    background: #3a1712;
  }
  input:focus-visible,
  button:focus-visible {
    outline: 2px solid #7fd4f0;
    outline-offset: 2px;
  }
  .card {
    border: 1px solid #c9a24a;
    border-radius: 6px;
    padding: 0.75rem 1rem;
    background: #1f1a0c;
    display: grid;
    gap: 0.5rem;
  }
  .card p {
    margin: 0;
  }
  .answer {
    border: 1px solid #2c4a56;
    border-radius: 6px;
    padding: 0.75rem 1rem;
    display: grid;
    gap: 0.4rem;
  }
  .answer p {
    margin: 0;
  }
  .text {
    font-size: 1.1rem;
    white-space: pre-wrap;
  }
  .asked,
  .muted,
  .hint {
    color: #9fc3d1;
  }
  .untrusted,
  .refused {
    color: #ffb4a8;
  }
  .model {
    color: #f2d28b;
  }
  .refused,
  .model {
    margin: 0;
  }
</style>
