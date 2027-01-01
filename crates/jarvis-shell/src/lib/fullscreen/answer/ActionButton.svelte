<script lang="ts">
  // The entry's one button (`action.ts`). It never leaves its place, so a
  // press that began on another of its roles does nothing, nor does the
  // second click of a double click: a click meant to send never stops the
  // answer it started. In push to talk it is held by the pointer, Space or
  // Enter, as the window's Space is, and every way the hold may end releases it.
  import { onDestroy } from "svelte";
  import { texts } from "../../texts";
  import IconButton from "../../ui/IconButton.svelte";
  import type { Hold } from "../microphone/hold";
  import type { Action, ActionKind } from "./action";

  let {
    action,
    busy = false,
    hold,
    onpress,
    describedBy,
  }: {
    action: Action;
    /** A command is on its way: a press does nothing. */
    busy?: boolean;
    /** Push to talk, shared with the window's Space. */
    hold: Hold;
    /** A click took the button's role. */
    onpress: (kind: ActionKind) => void;
    describedBy?: string;
  } = $props();

  /** The role under the finger or the key that went down, until its click. */
  let pressed: ActionKind | null = null;
  let held = false;
  let lasted = false;
  let timer: ReturnType<typeof setTimeout> | null = null;
  let hint = $state("");

  function start(): void {
    held = true;
    hold.press();
  }

  function release(): void {
    if (!held) return;
    held = false;
    hold.release();
  }

  // A mute, a mode change or a failing voice ends the hold under the finger.
  $effect(() => {
    if (!action.holds) release();
  });

  onDestroy(() => {
    if (timer !== null) clearTimeout(timer);
    release();
  });

  const presses = (event: KeyboardEvent) => event.key === " " || event.key === "Enter";

  function onpointerdown(event: PointerEvent & { currentTarget: HTMLElement }): void {
    if (event.button !== 0) return;
    pressed = action.kind;
    if (action.kind !== "hold") return;
    hint = "";
    lasted = false;
    timer = setTimeout(() => {
      lasted = true;
      timer = null;
    }, 0);
    // The release comes here wherever the pointer went meanwhile.
    event.currentTarget.setPointerCapture(event.pointerId);
    start();
  }

  function onkeydown(event: KeyboardEvent): void {
    if (!presses(event)) return;
    // A key held down would click again and again.
    if (event.repeat) return event.preventDefault();
    pressed = action.kind;
    if (action.kind !== "hold") return;
    event.preventDefault();
    start();
  }

  function onkeyup(event: KeyboardEvent): void {
    if (!presses(event)) return;
    // No click follows a key held to talk: its role is forgotten here.
    if (pressed === "hold") pressed = null;
    release();
  }

  function onclick(event: MouseEvent): void {
    const from = pressed;
    pressed = null;
    if (action.kind === "hold") {
      if (timer !== null) {
        clearTimeout(timer);
        timer = null;
      }
      if (!lasted) hint = texts.microphone.holdHint;
      lasted = false;
      return;
    }
    if (busy || action.off || event.detail > 1) return;
    if (from !== null && from !== action.kind) return;
    onpress(action.kind);
  }
</script>

<!-- A pointer leaves the focus where it was: Space goes on talking, and a
     text being typed keeps its field. -->
<IconButton
  class="primary"
  label={action.label}
  icon={action.icon}
  tip="above"
  lit={action.lit}
  danger={action.kind === "stop"}
  aria-disabled={action.off || busy ? true : undefined}
  aria-describedby={describedBy}
  onmousedown={(event) => event.preventDefault()}
  {onpointerdown}
  onpointerup={release}
  onpointercancel={release}
  onlostpointercapture={release}
  {onkeydown}
  {onkeyup}
  onblur={release}
  {onclick}
/>
<span class="visually-hidden" role="status">{hint}</span>

<style>
  /* No text selection nor touch gesture under a hold. */
  :global(.action.primary) {
    user-select: none;
    touch-action: none;
  }
</style>
