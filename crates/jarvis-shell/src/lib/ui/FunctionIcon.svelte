<script lang="ts">
  // A function's icon: the SVG file its plugin ships (`PluginInfo.iconSvg`),
  // the size of its box. The file is untrusted, so it is only ever an image
  // (a `data:` URL), where a browser runs no script and follows no link; its
  // shape masks the current colour, so it follows the theme. No file, or one
  // that does not load, gives the HUD's neutral icon.
  import Icon from "./Icon.svelte";

  let { svg }: { svg: string | null } = $props();

  const url = $derived(svg === null ? null : `data:image/svg+xml,${encodeURIComponent(svg)}`);
  /** The URL that did not load: another file is tried again. */
  let broken = $state<string | null>(null);
</script>

{#if url === null || url === broken}
  <Icon name="plugin" />
{:else}
  <span class="drawing" aria-hidden="true" style:--drawing={`url("${url}")`}></span>
  <!-- Never seen: a mask does not say that its file does not load. -->
  <img src={url} alt="" hidden onerror={() => (broken = url)} />
{/if}

<style>
  .drawing {
    display: block;
    width: 100%;
    height: 100%;
    background-color: currentColor;
    -webkit-mask: var(--drawing) center / contain no-repeat;
    mask: var(--drawing) center / contain no-repeat;
  }

  /* Forced colours would paint the shape in the ground's colour. */
  @media (forced-colors: active) {
    .drawing {
      forced-color-adjust: none;
      background-color: CanvasText;
    }
  }
</style>
