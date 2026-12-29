<script lang="ts">
  // The journey's last step (ADR-0072): the user's own shortcuts, as
  // the core reports them (`shortcuts.state`, never a key written here), a
  // sentence to try, and — when the microphone step was passed without a
  // « Jarvis » — the word that the wake word was not tried. The step has no
  // button of its own: the frame's « Terminer » ends the journey through
  // `onboarding.finish`, and the core then opens the HUD (ADR-0072 point 6).
  import { keyLabels } from "../../keys";
  import { currentKeySystem } from "../../platform";
  import type { ShortcutAction } from "../../protocol/ShortcutAction";
  import type { ShortcutStatus } from "../../protocol/ShortcutStatus";
  import { texts } from "../../texts";
  import Kbd from "../../ui/Kbd.svelte";

  let {
    shortcuts = null,
    wakeSkipped = false,
  }: {
    /** Each shortcut and its keys (`shortcuts.state`); `null` until read. */
    shortcuts?: ShortcutStatus[] | null;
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
  <h2 class="label">{texts.journey.ready.shortcuts}</h2>
  {#if shortcuts === null}
    <p class="note" role="status">{texts.journey.ready.loading}</p>
  {:else if rows.length === 0}
    <p class="note">{texts.journey.ready.none}</p>
  {:else}
    <ul class="shortcuts">
      {#each rows as row (row.action)}
        <li class="row">
          <div class="head">
            <span class="action">{texts.keys.actions[row.action]}</span>
            <span class="keys">
              <!-- One readable line for a screen reader; the drawn keys, read
                   apart, would run together as « CtrlShiftQ ». -->
              <span class="visually-hidden"
                >{texts.listening.keys(row.labels.join(" + "))}</span
              >
              <span class="kbds" aria-hidden="true"
                >{#each row.labels as label, index (index)}{#if index > 0}<span class="plus">+</span>{/if}<Kbd
                    >{label}</Kbd
                  >{/each}</span
              >
            </span>
          </div>
          {#if row.state !== "active"}
            <p class="note problem">{texts.listening.state[row.state]}</p>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}

  <div class="example">
    <p class="note">{texts.journey.ready.exampleLabel}</p>
    <p class="sentence">{texts.quoted(texts.journey.ready.example)}</p>
  </div>

  {#if wakeSkipped}
    <p class="note">{texts.journey.ready.notTested}</p>
  {/if}
</div>

<style>
  /* One column inside the frame's plane: the shortcuts, the sentence, the
     word about the wake word. No card, the frame's own four text widths. */
  .step {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    max-width: 460px;
    margin-top: var(--space-32);
  }

  .label {
    margin: 0;
    font-size: var(--text-body);
    font-weight: var(--weight-semibold);
    line-height: var(--leading-body);
    color: var(--color-text);
  }

  .shortcuts {
    width: 100%;
    margin: var(--space-8) 0 0;
    padding: 0;
    list-style: none;
  }

  .row {
    padding: var(--space-8) 0;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .row:last-child {
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-16);
  }

  .action {
    font-size: var(--text-body);
    line-height: var(--leading-body);
    color: var(--color-text-soft);
  }

  .kbds {
    display: inline-flex;
    align-items: baseline;
    gap: var(--space-4);
    flex-wrap: wrap;
  }

  .plus {
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .example {
    margin-top: var(--space-24);
  }

  .sentence {
    margin: var(--space-4) 0 0;
    font-size: var(--text-body);
    line-height: var(--leading-body);
    color: var(--color-text);
  }

  .note {
    margin: var(--space-12) 0 0;
    font-size: var(--text-small);
    line-height: var(--leading-list);
    color: var(--color-text-muted);
  }

  .example .note {
    margin: 0;
  }

  .problem {
    color: var(--color-danger);
  }
</style>
