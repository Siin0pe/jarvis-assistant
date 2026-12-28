<script lang="ts">
  // « Maintenir pour parler »: held by the pointer, Space or Enter, as the
  // window's Space is. Every way the hold may end releases it, the button
  // that goes away under it included: a change of mode or a mute removes
  // it, and an element removed gets no more event.
  import { onDestroy } from "svelte";
  import { texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import type { Hold } from "./hold";

  let { hold, label }: { hold: Hold; label?: string } = $props();

  let lasted = false;
  let timer: ReturnType<typeof setTimeout> | null = null;
  let hint = $state("");

  onDestroy(() => {
    if (timer !== null) clearTimeout(timer);
    hold.release();
  });

  function onpointerdown(event: PointerEvent & { currentTarget: HTMLElement }): void {
    if (event.button !== 0) return;
    hint = "";
    lasted = false;
    timer = setTimeout(() => {
      lasted = true;
      timer = null;
    }, 0);
    // The release comes here wherever the pointer went meanwhile.
    event.currentTarget.setPointerCapture(event.pointerId);
    hold.press();
  }

  function onclick(): void {
    if (timer !== null) {
      clearTimeout(timer);
      timer = null;
    }
    if (!lasted) hint = texts.microphone.holdHint;
    lasted = false;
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
    {onclick}
  >
    {label ?? texts.microphone.hold}
  </Button>
  <span class="visually-hidden" role="status">{hint}</span>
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
