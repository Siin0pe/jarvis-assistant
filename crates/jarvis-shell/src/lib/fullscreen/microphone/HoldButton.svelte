<script lang="ts">
  // « Maintenir pour parler »: held by the pointer, Space or Enter, as the
  // window's Space is. Every way the hold may end releases it, the button
  // that goes away under it included: a change of mode or a mute removes
  // it, and an element removed gets no more event.
  import { onDestroy } from "svelte";
  import { texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import type { Hold } from "./hold";

  let { hold, label = texts.microphone.hold }: { hold: Hold; label?: string } = $props();

  onDestroy(() => hold.release());

  function onpointerdown(event: PointerEvent & { currentTarget: HTMLElement }): void {
    if (event.button !== 0) return;
    // The release comes here wherever the pointer went meanwhile.
    event.currentTarget.setPointerCapture(event.pointerId);
    hold.press();
  }

  const holds = (event: KeyboardEvent) => event.key === " " || event.key === "Enter";

  function onkeydown(event: KeyboardEvent): void {
    if (!holds(event)) return;
    event.preventDefault();
    if (!event.repeat) hold.press();
  }

  function onkeyup(event: KeyboardEvent): void {
    if (holds(event)) hold.release();
  }
</script>

<span class="hold">
  <Button
    size="compact"
    {onpointerdown}
    onpointerup={hold.release}
    onpointercancel={hold.release}
    onlostpointercapture={hold.release}
    {onkeydown}
    {onkeyup}
    onblur={hold.release}
  >
    {label}
  </Button>
</span>

<style>
  /* No text selection nor touch gesture under the hold. */
  .hold :global(.button) {
    user-select: none;
    touch-action: none;
  }

  .hold :global(.button:active::before) {
    background: var(--color-accent-fill);
  }
</style>
