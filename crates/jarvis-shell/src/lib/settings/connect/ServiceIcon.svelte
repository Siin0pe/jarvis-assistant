<script lang="ts">
  // A service's icon, drawn in the stroke of `ui/FunctionIcon.svelte`, never
  // its brand's logo; a server found by a search has the letter it is given,
  // one given by its address a globe.
  // Decorative: the service's name is written beside it.
  import type { CatalogueId } from "../../protocol/CatalogueId";

  let { service, letter }: { service: CatalogueId | null; letter?: string } = $props();

  const DRAWINGS = {
    google_calendar: "M4 6h16v14H4zM4 10h16M8 3v5M16 3v5M8 14h3M13 14h3M8 17h3",
    gmail: "M3 6h18v13H3zM3 7l9 7 9-7",
    google_drive: "M3 6h6l2 2.5h10v10.5H3z",
    google_sheets: "M4 4h16v16H4zM4 9h16M4 14h16M10 9v11",
    google_docs: "M5 3h9l5 5v13H5zM14 3v5h5M9 12h6M9 16h4",
    google_slides: "M3 5h18v11H3zM12 16v4M8 20h8",
    outlook: "M3 7h18v12H3zM3 7l9 7 9-7M7 4h10v3",
    outlook_calendar: "M4 6h16v14H4zM4 10h16M8 3v5M16 3v5M8 15h8",
  } satisfies Record<CatalogueId, string>;
  const GLOBE =
    "M12 3.5a8.5 8.5 0 1 1 0 17a8.5 8.5 0 1 1 0-17M3.5 12h17M12 3.5c5 5 5 12 0 17M12 3.5c-5 5-5 12 0 17";
</script>

<span class="icon">
  {#if service === null && letter}
    <span class="letter" aria-hidden="true">{letter}</span>
  {:else}
    <svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">
      <path d={service === null ? GLOBE : DRAWINGS[service]}></path>
    </svg>
  {/if}
</span>

<style>
  .icon {
    display: grid;
    flex: none;
    place-items: center;
    width: var(--space-32);
    height: var(--space-32);
    border: var(--stroke-hairline) solid var(--color-line);
    background: var(--color-surface-raised);
    color: var(--color-accent);
  }

  .letter {
    font-weight: var(--weight-semibold);
    text-transform: uppercase;
  }

  svg {
    width: var(--space-16);
    height: var(--space-16);
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
