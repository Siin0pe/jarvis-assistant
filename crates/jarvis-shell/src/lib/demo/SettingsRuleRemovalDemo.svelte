<script lang="ts">
  // `?demo=settings_rule_removal&t=<ms>`: a rule taken off a tool of
  // « Fichiers », in « Fonctions », the way the capture bench steps a GIF:
  // each frame is a fresh page at its own `t`, and the page plays the
  // user's moves up to that instant. Until `FOCUS_MS` the list is at rest;
  // then the first rule's « Retirer » has the keyboard focus; at `PRESS_MS`
  // it is pressed, the demo core accepts and the list closes up. The part stays `aria-busy`
  // until the moves of its instant are done, so a capture waits for them.
  import { tick } from "svelte";
  import { parseDemoParams } from "./params";
  import SettingsDemo from "./SettingsDemo.svelte";

  const FOCUS_MS = 600;
  const PRESS_MS = 1400;

  let busy = $state(true);
  let root: HTMLElement | undefined = $state();

  /** The first rule's « Retirer », once the section has read the settings. */
  async function firstRemove(): Promise<HTMLButtonElement> {
    for (;;) {
      const button = root?.querySelector<HTMLButtonElement>(".rules li button");
      if (button) return button;
      await new Promise((resolve) => requestAnimationFrame(resolve));
    }
  }

  async function play(): Promise<void> {
    const at = parseDemoParams(location.search)?.atMs ?? 0;
    const button = await firstRemove();
    // The rules sit below the tools: the capture bench cannot scroll.
    button.closest(".rules")?.scrollIntoView({ block: "end" });
    if (at >= FOCUS_MS) button.focus({ focusVisible: true } as FocusOptions);
    if (at >= PRESS_MS) {
      const count = root?.querySelectorAll(".rules li").length ?? 0;
      button.click();
      while ((root?.querySelectorAll(".rules li").length ?? 0) === count) {
        await new Promise((resolve) => requestAnimationFrame(resolve));
      }
    }
    await tick();
    busy = false;
  }

  void play();
</script>

<div bind:this={root} aria-busy={busy} class="contents">
  <SettingsDemo section="functions" plugin="jarvis.files" />
</div>

<style>
  /* Lays out nothing: the window fills the page as in every other demo. */
  .contents {
    display: contents;
  }
</style>
