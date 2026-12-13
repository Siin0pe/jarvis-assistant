<script lang="ts">
  // A function's icon, chosen by name in its manifest (`[plugin] icon`) and
  // drawn here, in the HUD's stroke: 1.5 px lines in the current colour on
  // a 24 px grid, the size of its box. Decorative: the button or the row
  // that holds it carries the function's name.
  // The drawings are Feather Icons' `bell`, `calendar`, `mail`, `folder`,
  // `file-text`, `monitor`, `book-open`, `search` and `edit-3` (MIT,
  // © Cole Bemis).
  import type { PluginIcon } from "../protocol/PluginIcon";

  let { icon }: { icon: PluginIcon } = $props();
</script>

<svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">
  {#if icon === "bell"}
    <path d="M18 8A6 6 0 0 0 6 8c0 7-3 9-3 9h18s-3-2-3-9"></path>
    <path d="M13.73 21a2 2 0 0 1-3.46 0"></path>
  {:else if icon === "calendar"}
    <rect x="3" y="4" width="18" height="18" rx="2" ry="2"></rect>
    <path d="M16 2v4M8 2v4M3 10h18"></path>
  {:else if icon === "mail"}
    <path d="M4 4h16c1.1 0 2 .9 2 2v12c0 1.1-.9 2-2 2H4c-1.1 0-2-.9-2-2V6c0-1.1.9-2 2-2z"></path>
    <path d="M22 6l-10 7L2 6"></path>
  {:else if icon === "folder"}
    <path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"></path>
  {:else if icon === "document"}
    <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"></path>
    <path d="M14 2v6h6M16 13H8M16 17H8M10 9H8"></path>
  {:else if icon === "monitor"}
    <rect x="2" y="3" width="20" height="14" rx="2" ry="2"></rect>
    <path d="M8 21h8M12 17v4"></path>
  {:else if icon === "book"}
    <path d="M2 3h6a4 4 0 0 1 4 4v14a3 3 0 0 0-3-3H2z"></path>
    <path d="M22 3h-6a4 4 0 0 0-4 4v14a3 3 0 0 1 3-3h7z"></path>
  {:else if icon === "search"}
    <circle cx="11" cy="11" r="8"></circle>
    <path d="M21 21l-4.35-4.35"></path>
  {:else if icon === "pen"}
    <path d="M12 20h9"></path>
    <path d="M16.5 3.5a2.121 2.121 0 0 1 3 3L7 19l-4 1 1-4L16.5 3.5z"></path>
  {/if}
</svg>

<style>
  svg {
    display: block;
    width: 100%;
    height: 100%;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
