<script lang="ts">
  // The full screen's discreet actions: the settings, the history, the way
  // to the orb (as Escape), the minimal view and the help, in the header's top
  // right corner. In the minimal view only its button stays, to show all
  // again: the same element, so it keeps the focus. The
  // help lists the keys that work: shown on a click, closed by a second click,
  // Escape, or the focus leaving the corner. Each action is an `IconButton`,
  // named for a screen reader and in its tooltip.
  // The help is a panel titled « Raccourcis »: each line draws its
  // keys as keys and names the action beside them, in a chamfered frame
  // lined with the accent, as the cards. It fades in and out, still under
  // `prefers-reduced-motion`.
  // While a downloaded update waits, the gear carries a small square in the
  // accent, the still mark of `StatusBadge`, and its name says so; the page
  // decides where the gear leads.
  import { texts } from "../../texts";
  import IconButton from "../../ui/IconButton.svelte";
  import Kbd from "../../ui/Kbd.svelte";
  import type { KeyHint } from "../keys";

  let {
    onsettings,
    onhistory,
    onreduce,
    onminimal,
    minimal = false,
    hints = [],
    updateReady = false,
  }: {
    onsettings: () => void;
    onhistory: () => void;
    /** Reduces Jarvis to the orb. */
    onreduce: () => void;
    /** Switches the minimal view; no button without it. */
    onminimal?: () => void;
    /** Whether the minimal view is on. */
    minimal?: boolean;
    /** The keys that work, as the help lists them; no help without one. */
    hints?: readonly KeyHint[];
    /** Whether a downloaded update waits for a restart. */
    updateReady?: boolean;
  } = $props();

  const settingsLabel = $derived(updateReady ? texts.nav.settingsUpdate : texts.nav.settings);
  const viewLabel = $derived(minimal ? texts.nav.showAll : texts.nav.minimalView);

  let helpOpen = $state(false);
  const helpId = $props.id();

  // Ctrl+E leaves the focus on the help's button, which goes with no focusout.
  $effect.pre(() => {
    if (minimal) helpOpen = false;
  });

  function onkeydown(event: KeyboardEvent): void {
    // Escape closes the help first; the window's Escape (reduce) waits.
    if (event.key === "Escape" && helpOpen) {
      event.preventDefault();
      event.stopPropagation();
      helpOpen = false;
    }
  }

  function onfocusout(event: FocusEvent): void {
    const to = event.relatedTarget;
    if (!(to instanceof Node && (event.currentTarget as Node).contains(to))) helpOpen = false;
  }
</script>

<div class="corner" {onfocusout}>
  {#if !minimal}
    <IconButton label={settingsLabel} icon="settings" tip="below-end" mark={updateReady} onclick={onsettings} />
    <IconButton label={texts.nav.history} icon="history" tip="below-end" onclick={onhistory} />
    <IconButton label={texts.nav.reduce} icon="reduce" tip="below-end" onclick={onreduce} />
  {/if}
  {#if onminimal !== undefined}
    <!-- A pointer leaves the focus where it was: this button stays, and Space
         would switch the view again instead of talking. -->
    <IconButton
      label={texts.nav.minimalView}
      tipText={viewLabel}
      icon={minimal ? "restore" : "minimal"}
      tip="below-end"
      pressed={minimal}
      onmousedown={(event) => event.preventDefault()}
      onclick={onminimal}
    />
  {/if}
  {#if !minimal && hints.length > 0}
    <IconButton
      label={texts.nav.help}
      icon="help"
      tip={helpOpen ? undefined : "below-end"}
      aria-expanded={helpOpen}
      aria-controls={helpId}
      {onkeydown}
      onclick={() => (helpOpen = !helpOpen)}
    />
    <div class="help" id={helpId} role="group" aria-labelledby="{helpId}-title" hidden={!helpOpen}>
      <p class="title" id="{helpId}-title">{texts.keys.title}</p>
      <dl>
        {#each hints as hint (hint.action)}
          <dt>
            <span class="visually-hidden">{hint.keys.join(" + ")}</span>
            <span class="keys" aria-hidden="true">
              {#each hint.keys as key, i (i)}{#if i > 0}<span class="plus">+</span>{/if}<Kbd>{key}</Kbd>{/each}
            </span>
          </dt>
          <dd>{hint.action}</dd>
        {/each}
      </dl>
    </div>
  {/if}
</div>

<style>
  .corner {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }

  /* The cards' frame (`ApprovalCard`): an accent hairline and the scrim, the
     top left and bottom right corners cut. The shape is drawn on `::before`
     and `::after`, so nothing focusable is clipped (WCAG 2.4.7). */
  .help {
    position: absolute;
    top: 100%;
    right: 0;
    z-index: var(--layer-popover);
    isolation: isolate;
    display: block;
    margin-top: var(--space-4);
    padding: var(--space-12) var(--space-16) var(--space-16);
    color: var(--color-text);
    font-family: var(--font-sans);
    white-space: nowrap;
    filter: drop-shadow(var(--shadow-card));
    opacity: 1;
    transform: none;
    /* A short fade and slide from the button; `display` follows, so the
       panel also fades out before it leaves the layout. */
    transition:
      opacity var(--duration-word) var(--ease-out),
      transform var(--duration-word) var(--ease-out),
      display var(--duration-word) allow-discrete;
  }

  .help[hidden] {
    display: none;
    opacity: 0;
    transform: translateY(calc(-1 * var(--space-4)));
  }

  @starting-style {
    .help {
      opacity: 0;
      transform: translateY(calc(-1 * var(--space-4)));
    }
  }

  .help::before,
  .help::after {
    content: "";
    position: absolute;
    z-index: var(--layer-under);
    clip-path: var(--clip-chamfer-md);
  }

  .help::before {
    inset: 0;
    background: var(--color-line-strong);
  }

  .help::after {
    inset: var(--stroke-hairline);
    background: var(--color-scrim);
  }

  .title {
    margin: 0 0 var(--space-12);
    padding-bottom: var(--space-8);
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
    color: var(--color-accent);
    font-family: var(--font-condensed);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
    letter-spacing: var(--tracking-condensed);
  }

  dl {
    display: grid;
    grid-template-columns: auto auto;
    align-items: center;
    gap: var(--space-8) var(--space-16);
    margin: 0;
  }

  dt {
    display: flex;
  }

  .keys {
    display: inline-flex;
    align-items: center;
    gap: var(--space-4);
  }

  .plus {
    color: var(--color-text-muted);
    font-size: var(--text-small);
  }

  dd {
    margin: 0;
    color: var(--color-text-soft);
    font-size: var(--text-small);
  }

  @media (prefers-reduced-motion: reduce) {
    .help {
      transition: none;
    }
  }
</style>
