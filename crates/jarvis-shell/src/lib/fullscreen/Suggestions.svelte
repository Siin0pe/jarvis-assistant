<script lang="ts">
  // The requests offered at rest under the answer: a row of buttons, each
  // sending its visible phrase through `turn.submit` as if typed (JAR-544).
  // A click or Enter sends; while the core answers every button is marked
  // `aria-disabled` and the focus stays where it is, so a refusal is said
  // under the row without losing the keyboard place.
  import type { Send } from "../bridge/send";
  import { type Sentence, texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import Message from "../ui/Message.svelte";
  import { refusal } from "./answer/entry";
  import type { Suggestion } from "./suggestions";

  let {
    suggestions,
    send,
  }: {
    suggestions: readonly Suggestion[];
    send: Send;
  } = $props();

  let sending = $state(false);
  let error: Sentence | null = $state(null);

  async function submit(text: string): Promise<void> {
    if (sending || text.trim() === "") return;
    sending = true;
    error = null;
    try {
      const outcome = await send({ type: "turn.submit", text, attachments: null });
      error = refusal(outcome) === null ? null : () => refusal(outcome) ?? "";
    } catch {
      error = () => texts.entry.unreachable;
    } finally {
      sending = false;
    }
  }

  function onkey(event: KeyboardEvent, text: string): void {
    if (event.key !== "Enter" || event.repeat) return;
    event.preventDefault();
    void submit(text);
  }
</script>

<div class="suggestions" role="group" aria-label={texts.suggestions.label}>
  {#each suggestions as suggestion (suggestion.id)}
    <Button
      lang={suggestion.lang}
      size="compact"
      variant="secondary"
      aria-disabled={sending ? "true" : undefined}
      onclick={() => void submit(suggestion.text)}
      onkeydown={(event) => onkey(event, suggestion.text)}
    >
      {suggestion.text}
    </Button>
  {/each}
  {#if error !== null}
    <Message tone="error" class="suggestions-error" role="alert">{error()}</Message>
  {/if}
</div>

<style>
  .suggestions {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: var(--space-8);
    max-width: 100%;
    min-height: var(--target-compact);
  }

  :global(.suggestions-error) {
    position: absolute;
    top: 100%;
    left: 50%;
    transform: translateX(-50%);
    margin: var(--space-4) 0 0;
    white-space: nowrap;
  }
</style>
