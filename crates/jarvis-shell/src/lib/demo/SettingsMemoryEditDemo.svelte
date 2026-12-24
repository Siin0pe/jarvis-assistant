<script lang="ts">
  // `?demo=settings_memory_edit`: « Écoute et mémoire » with the first memory
  // being corrected, the way the capture bench cannot click. The part stays
  // `aria-busy` until the field is open, so a capture waits for it.
  import { tick } from "svelte";
  import SettingsDemo from "./SettingsDemo.svelte";

  let busy = $state(true);
  let root: HTMLElement | undefined = $state();

  async function play(): Promise<void> {
    let button: HTMLButtonElement | null | undefined;
    while (!(button = root?.querySelector<HTMLButtonElement>("[data-edit]"))) {
      await new Promise((resolve) => requestAnimationFrame(resolve));
    }
    button.click();
    await tick();
    busy = false;
  }

  void play();
</script>

<div bind:this={root} aria-busy={busy} class="contents">
  <SettingsDemo section="listening" stream="rest" />
</div>

<style>
  /* Lays out nothing: the window fills the page as in every other demo. */
  .contents {
    display: contents;
  }
</style>
