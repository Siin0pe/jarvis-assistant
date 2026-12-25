<script lang="ts">
  // The full screen's discreet actions: the settings, the history, the way
  // to the orb (as Escape) and the help, in the header's top right corner. The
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
    hints = [],
    updateReady = false,
  }: {
    onsettings: () => void;
    onhistory: () => void;
    /** Reduces Jarvis to the orb. */
    onreduce: () => void;
    /** The keys that work, as the help lists them; no help without one. */
    hints?: readonly KeyHint[];
    /** Whether a downloaded update waits for a restart. */
    updateReady?: boolean;
  } = $props();

  const settingsLabel = $derived(updateReady ? texts.nav.settingsUpdate : texts.nav.settings);

  let helpOpen = $state(false);
  const helpId = $props.id();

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
  {#if hints.length > 0}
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
    color: rgb(var(--color-accent-rgb) / var(--icon-rest-alpha));
    cursor: pointer;
    transition: color var(--duration-switch) var(--ease-fade);
  }

  .action:hover,
  .action:focus-visible,
  .action[aria-expanded="true"] {
    color: var(--color-accent);
  }

  /* The ring is a box on the 44 px target, not on the 20 px drawing. */
  .action:focus-visible {
    outline-offset: calc(-1 * var(--focus-offset));
  }

  /* `StatusBadge`'s still square, by the gear's top right. */
  .mark {
    position: absolute;
    top: var(--space-10);
    right: var(--space-10);
    width: var(--space-6);
    height: var(--space-6);
    background: var(--color-accent);
  }

  svg {
    width: 20px;
    height: 20px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .tooltip {
    position: absolute;
    /* Against the button: the pointer can move onto it (WCAG 1.4.13). */
    top: 100%;
    /* In the top right corner: it opens toward the screen. */
    right: 0;
    z-index: 1;
    padding: var(--space-2) var(--space-8);
    border: var(--stroke-hairline) solid var(--color-line);
    background: var(--color-surface-raised);
    color: var(--color-text);
    font-family: var(--font-condensed);
    font-size: var(--text-caption);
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
    --clip-help: polygon(
      var(--chamfer-md) 0,
      100% 0,
      100% calc(100% - var(--chamfer-md)),
      calc(100% - var(--chamfer-md)) 100%,
      0 100%,
      0 var(--chamfer-md)
    );
    position: absolute;
    top: 100%;
    right: 0;
    z-index: 2;
    isolation: isolate;
    display: block;
    margin-top: var(--space-6);
    padding: var(--space-14) var(--space-18) var(--space-16);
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
    transform: translateY(calc(-1 * var(--space-6)));
  }

  @starting-style {
    .help {
      opacity: 0;
      transform: translateY(calc(-1 * var(--space-6)));
    }
  }

  .help::before,
  .help::after {
    content: "";
    position: absolute;
    z-index: -1;
    clip-path: var(--clip-help);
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
    gap: var(--space-10) var(--space-20);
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
    font-size: var(--text-micro);
  }

  dd {
    margin: 0;
    color: var(--color-text-soft);
    font-size: var(--text-caption);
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
