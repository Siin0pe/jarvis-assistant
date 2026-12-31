<script lang="ts">
  // The question of the first launch: shown while the core says
  // to ask (`autostart.get`), until the user answers. Not a dialog: Jarvis
  // is usable with the question left there, and nothing changes without an
  // answer. A « no » is remembered by the core.
  import type { Send } from "../bridge/send";
  import { type Sentence, texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import Panel from "../ui/Panel.svelte";
  import Message from "../ui/Message.svelte";
  import { askAutostart } from "./autostart";

  let { send }: { send: Send } = $props();

  let ask = $state(false);
  let busy = $state(false);
  let problem: Sentence | null = $state(null);
  /** The answer's outcome, read by a screen reader once the card is gone. */
  let announced = $state("");
  let outcomeLine: HTMLParagraphElement;

  async function load(): Promise<void> {
    const answer = await askAutostart(send, { type: "autostart.get" });
    ask = answer.kind === "ready" && answer.autostart.ask;
  }

  async function answer(enabled: boolean): Promise<void> {
    if (busy) return;
    busy = true;
    problem = null;
    const outcome = await askAutostart(send, { type: "autostart.set", enabled });
    busy = false;
    if (outcome.kind === "unreachable") problem = () => texts.autostart.unreachable;
    // The core keeps a « no » even when the system then fails: only a « yes »
    // that did not take stays asked.
    else if (enabled && !(outcome.kind === "ready" && outcome.autostart.enabled)) problem = () => texts.autostart.changeFailed;
    else {
      ask = false;
      // The pressed button goes with the card: the focus stays in its place.
      outcomeLine.focus();
      announced = enabled ? texts.autostart.accepted : texts.autostart.declined;
    }
  }

  void load();
</script>

<p class="visually-hidden" role="status" tabindex="-1" bind:this={outcomeLine}>{announced}</p>

{#if ask}
  <div class="question">
    <Panel title={texts.autostart.question} look="line">
      <Message tone="error" class="autostart-problem" role="status">{problem?.() ?? ""}</Message>
      <div class="buttons">
        <Button variant="primary" aria-disabled={busy} onclick={() => void answer(true)}>{texts.autostart.yes}</Button>
        <Button aria-disabled={busy} onclick={() => void answer(false)}>{texts.autostart.no}</Button>
      </div>
    </Panel>
  </div>
{/if}

<style>
  /* Under the header, on the left, past the function bar and short of the
     core: the notices pile up on the right, the approval card waits at the
     bottom right. */
  .question {
    position: fixed;
    left: calc(var(--space-24) + var(--space-16) + var(--space-48));
    top: 120px;
    width: min(360px, calc(50% - 192px));
  }

  p {
    margin: 0;
    font-size: var(--text-small);
    line-height: 1.5;
  }

  :global(.autostart-problem) {
    line-height: 1.5;
  }

  :global(.autostart-problem:not(:empty)) {
    margin-top: var(--space-8);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8);
    margin-top: var(--space-16);
  }
</style>
