<script lang="ts">
  // The full screen's discreet actions (JAR-194): the settings, the history
  // and the help, in the header's top left corner (JAR-221). The help lists
  // the keys that work, which the screen no longer writes: shown on a click,
  // closed by a second click, Escape, or the focus leaving the corner. Real buttons,
  // named for a screen reader by their `aria-label` and their tooltip; the
  // icons are inline SVG, drawn in the accent colour dimmed at rest and lit on
  // hover or focus. They replace the framed text chips « Réglages » and
  // « Historique » the mockup put among the plugins.
  // The gear is the `settings` path of Feather Icons (MIT, © Cole Bemis).
  import { texts } from "../../texts";

  let {
    onsettings,
    onhistory,
    hints = [],
  }: {
    onsettings: () => void;
    onhistory: () => void;
    /** The keys that work, as the help lists them; no help without one. */
    hints?: readonly string[];
  } = $props();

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
  <button type="button" class="action" aria-label={texts.nav.settings} onclick={onsettings}>
    <svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">
      <circle cx="12" cy="12" r="3.1"></circle>
      <path
        d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"
      ></path>
    </svg>
    <span class="tooltip" aria-hidden="true">{texts.nav.settings}</span>
  </button>
  <button type="button" class="action" aria-label={texts.nav.history} onclick={onhistory}>
    <svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">
      <path d="M3 12a9 9 0 1 0 3.2-6.88L3 8"></path>
      <path d="M3 3v5h5"></path>
      <path d="M12 7v5l3 1.8"></path>
    </svg>
    <span class="tooltip" aria-hidden="true">{texts.nav.history}</span>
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
    <ul class="help" id={helpId} hidden={!helpOpen}>
      {#each hints as hint (hint)}<li>{hint}</li>{/each}
    </ul>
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
  .action:focus-visible {
    color: var(--color-accent);
  }

  /* The ring is a box on the 44 px target, not on the 20 px drawing. */
  .action:focus-visible {
    outline-offset: calc(-1 * var(--focus-offset));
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
    /* In the top left corner (JAR-221): it opens toward the screen. */
    left: 0;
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

  .help {
    position: absolute;
    top: 100%;
    left: 0;
    z-index: 2;
    margin: var(--space-4) 0 0;
    padding: var(--space-10) var(--space-14);
    list-style: none;
    border: var(--stroke-hairline) solid var(--color-line);
    background: var(--color-surface-raised);
    color: var(--color-text);
    font-size: var(--text-caption);
    line-height: 1.7;
    white-space: nowrap;
  }

  .help[hidden] {
    display: none;
  }

  .action:hover .tooltip,
  .action:focus-visible .tooltip {
    opacity: 1;
    visibility: visible;
  }
</style>
