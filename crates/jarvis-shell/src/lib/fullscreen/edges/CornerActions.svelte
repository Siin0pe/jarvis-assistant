<script lang="ts">
  // The full screen's discreet actions: the settings, the history, the way
  // to the orb (as Escape), the minimal view and the help, in the header's top
  // right corner. In the minimal view only its button stays, to show all
  // again: the same element, so it keeps the focus. The
  // help lists the keys that work: shown on a click, closed by a second click,
  // Escape, or the focus leaving the corner. Real buttons, named for a screen reader by their
  // `aria-label` and their tooltip; the icons are inline SVG, drawn in the
  // accent colour dimmed at rest and lit on hover or focus.
  // The help is a panel titled « Raccourcis »: each line draws its
  // keys as keys and names the action beside them, in a chamfered frame
  // lined with the accent, as the cards. It fades in and out, still under
  // `prefers-reduced-motion`.
  // While a downloaded update waits, the gear carries a small square in the
  // accent, the still mark of `StatusBadge`, and its name says so; the page
  // decides where the gear leads.
  // The gear is the `settings` path of Feather Icons (MIT, © Cole Bemis).
  import { texts } from "../../texts";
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
    <button type="button" class="action" aria-label={settingsLabel} onclick={onsettings}>
      <svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">
        <circle cx="12" cy="12" r="3.1"></circle>
        <path
          d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"
        ></path>
      </svg>
      {#if updateReady}<span class="mark" aria-hidden="true"></span>{/if}
      <span class="tooltip" aria-hidden="true">{settingsLabel}</span>
    </button>
    <button type="button" class="action" aria-label={texts.nav.history} onclick={onhistory}>
      <svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">
        <path d="M3 12a9 9 0 1 0 3.2-6.88L3 8"></path>
        <path d="M3 3v5h5"></path>
        <path d="M12 7v5l3 1.8"></path>
      </svg>
      <span class="tooltip" aria-hidden="true">{texts.nav.history}</span>
    </button>
    <button type="button" class="action" aria-label={texts.nav.reduce} onclick={onreduce}>
      <!-- A screen, and the orb at its bottom right. -->
      <svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">
        <path d="M10.5 19H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v4.5"></path>
        <circle cx="17.5" cy="16.5" r="3.5"></circle>
      </svg>
      <span class="tooltip" aria-hidden="true">{texts.nav.reduce}</span>
    </button>
  {/if}
  {#if onminimal !== undefined}
    <!-- A pointer leaves the focus where it was: this button stays, and Space
         would switch the view again instead of talking. -->
    <button
      type="button"
      class="action"
      aria-label={viewLabel}
      onmousedown={(event) => event.preventDefault()}
      onclick={onminimal}
    >
      <svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">
        {#if minimal}
          <!-- The panels back, around. -->
          <path d="M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z"></path>
        {:else}
          <!-- The orb and a line of words. -->
          <circle cx="12" cy="9" r="5"></circle>
          <path d="M5 18h14M8 21h8"></path>
        {/if}
      </svg>
      <span class="tooltip" aria-hidden="true">{viewLabel}</span>
    </button>
  {/if}
  {#if !minimal && hints.length > 0}
    <button
      type="button"
      class="action"
      aria-label={texts.nav.help}
      aria-expanded={helpOpen}
      aria-controls={helpId}
      {onkeydown}
      onclick={() => (helpOpen = !helpOpen)}
    >
      <svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">
        <circle cx="12" cy="12" r="9"></circle>
        <path d="M9.6 9.3a2.5 2.5 0 0 1 4.8 1c0 1.7-2.4 2.2-2.4 3.7"></path>
        <path d="M12 17.2h.01"></path>
      </svg>
      {#if !helpOpen}<span class="tooltip" aria-hidden="true">{texts.nav.help}</span>{/if}
    </button>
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

  .action {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--target-min);
    height: var(--target-min);
    padding: 0;
    border: 0;
    background: transparent;
    /* The accent, dimmed at rest and lit on hover or focus (ENF-07: 3:1
       at rest, 4.5:1 lit; `contrast.test.mjs` checks both themes). */
    color: var(--color-accent-rest);
    cursor: pointer;
    transition: color var(--duration-switch) var(--ease-fade);
  }

  .action:hover,
  .action:focus-visible,
  .action[aria-expanded="true"] {
    color: var(--color-accent);
  }

  /* The ring is a box on the target, not on the drawing. */
  .action:focus-visible {
    outline-offset: calc(-1 * var(--focus-offset));
  }

  /* `StatusBadge`'s still square, by the gear's top right. */
  .mark {
    position: absolute;
    top: var(--space-8);
    right: var(--space-8);
    width: var(--space-8);
    height: var(--space-8);
    background: var(--color-accent);
  }

  svg {
    width: var(--icon);
    height: var(--icon);
    fill: none;
    stroke: currentColor;
    stroke-width: var(--stroke-icon);
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .tooltip {
    position: absolute;
    /* Against the button: the pointer can move onto it (WCAG 1.4.13). */
    top: 100%;
    /* In the top right corner: it opens toward the screen. */
    right: 0;
    z-index: var(--layer-raised);
    padding: var(--space-4) var(--space-8);
    border: var(--stroke-hairline) solid var(--color-line);
    background: var(--color-surface-raised);
    color: var(--color-text);
    font-family: var(--font-condensed);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
    letter-spacing: var(--tracking-condensed);
    white-space: nowrap;
    opacity: 0;
    visibility: hidden;
    transition:
      opacity var(--duration-switch) var(--ease-fade),
      visibility var(--duration-switch);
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

  .action:hover .tooltip,
  .action:focus-visible .tooltip {
    opacity: 1;
    visibility: visible;
  }
</style>
