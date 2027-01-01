<script lang="ts">
  // The journey's last step (ADR-0072): the user's own shortcuts, as
  // the core reports them (`shortcuts.state`, never a key written here), the
  // start with the computer (the settings' switch, ADR-0050), a sentence to
  // try, and — when the microphone step was passed without a
  // « Jarvis » — the word that the wake word was not tried. The step ends
  // nothing of its own: the frame's « Terminer » ends the journey through
  // `onboarding.finish`, and the core then opens the HUD (ADR-0072 point 6).
  import type { Send } from "../../bridge/send";
  import { keyLabels } from "../../keys";
  import { currentKeySystem } from "../../platform";
  import type { ShortcutAction } from "../../protocol/ShortcutAction";
  import type { ShortcutStatus } from "../../protocol/ShortcutStatus";
  import AutostartRow from "../../settings/AutostartRow.svelte";
  import { texts } from "../../texts";
  import Kbd from "../../ui/Kbd.svelte";
  import Row from "../../ui/Row.svelte";
  import Message from "../../ui/Message.svelte";

  let {
    shortcuts = null,
    send,
    wakeSkipped = false,
  }: {
    /** Each shortcut and its keys (`shortcuts.state`); `null` until read. */
    shortcuts?: ShortcutStatus[] | null;
    /** Sends the start with the computer's commands. */
    send: Send;
    /** The microphone step was passed without one « Jarvis » (ADR-0072 point 2). */
    wakeSkipped?: boolean;
  } = $props();

  /** The three shortcuts, in the core's order. */
  const ORDER: readonly ShortcutAction[] = ["wake", "pause", "stop"];
  const system = currentKeySystem();

  /** What to draw: the shortcuts the core names, each with its keys as a keyboard shows them. */
  const rows = $derived(
    ORDER.flatMap((action) => {
      const shortcut = shortcuts?.find((one) => one.action === action);
      return shortcut === undefined
        ? []
        : [{ action, state: shortcut.state, labels: keyLabels(shortcut.keys, system) }];
    }),
  );
</script>

<div class="step">
  <h2 class="visually-hidden">{texts.journey.ready.shortcuts}</h2>
  {#if shortcuts === null}
    <p class="note text-caption" role="status">{texts.journey.ready.loading}</p>
  {:else if rows.length === 0}
    <p class="note text-caption">{texts.journey.ready.none}</p>
  {:else}
    <ul class="shortcuts">
      {#each rows as row (row.action)}
        <Row as="li" title={texts.keys.actions[row.action]}>
          {#if row.state !== "active"}
            <Message tone="error" class="shortcut-state">{texts.listening.state[row.state]}</Message>
          {/if}
          {#snippet actions()}
            <span class="keys">
              <!-- One readable line for a screen reader; the drawn keys, read
                   apart, would run together as « CtrlShiftQ ». -->
              <span
                class="visually-hidden"
                >{texts.listening.keys(row.labels.join(" + "))}</span
              >
              <span class="kbds" aria-hidden="true"
                >{#each row.labels as label, index (index)}<Kbd
                    >{label}</Kbd
                  >{/each}</span
              >
            </span>
          {/snippet}
        </Row>
      {/each}
    </ul>
  {/if}

  <AutostartRow {send} />

  <p class="example text-body">{texts.journey.ready.exampleLabel} {texts.quoted(texts.journey.ready.example)}</p>

  {#if wakeSkipped}
    <p class="note text-caption">{texts.journey.ready.notTested}</p>
  {/if}
</div>

<style>
  .step {
    display: grid;
    gap: var(--space-12);
  }

  h2 {
    margin: 0;
  }

  .shortcuts {
    display: grid;
    gap: var(--space-12);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .kbds {
    display: inline-flex;
    align-items: baseline;
    gap: var(--space-4);
    flex-wrap: wrap;
  }

  .example,
  .note {
    margin: 0;
    color: var(--color-text-muted);
  }

  :global(.shortcut-state) {
    margin: var(--space-12) 0 0;
  }
</style>
