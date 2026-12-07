<script lang="ts">
  // The 10 px cyan brackets on a box's corners (the full screen's panels,
  // the Office cards). The box is positioned; the brackets ignore the mouse.
  let { count = "four" }: { count?: "four" | "two" } = $props();
</script>

<span class="corner tl" aria-hidden="true"></span>
<span class="corner br" aria-hidden="true"></span>
{#if count === "four"}
  <span class="corner tr" aria-hidden="true"></span>
  <span class="corner bl" aria-hidden="true"></span>
{/if}

<style>
  .corner {
    position: absolute;
    width: var(--bracket-size);
    height: var(--bracket-size);
    border: 0 solid var(--color-accent);
    pointer-events: none;
  }

  .tl {
    inset: 0 auto auto 0;
    border-width: var(--stroke-hairline) 0 0 var(--stroke-hairline);
  }

  .tr {
    inset: 0 0 auto auto;
    border-width: var(--stroke-hairline) var(--stroke-hairline) 0 0;
  }

  .bl {
    inset: auto auto 0 0;
    border-width: 0 0 var(--stroke-hairline) var(--stroke-hairline);
  }

  .br {
    inset: auto 0 0 auto;
    border-width: 0 var(--stroke-hairline) var(--stroke-hairline) 0;
  }
</style>
