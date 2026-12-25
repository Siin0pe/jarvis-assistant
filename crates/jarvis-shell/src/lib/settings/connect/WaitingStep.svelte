<script lang="ts">
  // The third step: the sign-in in the browser, with a way to open the lost
  // page again and one that really stops the wait.
  import { texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import Actions from "./Actions.svelte";
  import Spinner from "./Spinner.svelte";

  let {
    who,
    signingIn,
    working,
    reducedMotion,
    onreopen,
    oncancel,
  }: {
    /** Whose sign-in page it is. */
    who: string;
    /** The page is open in the browser. */
    signingIn: boolean;
    /** A command is under way. */
    working: boolean;
    reducedMotion: boolean | null | undefined;
    onreopen: () => void;
    oncancel: () => void;
  } = $props();

  let stop: HTMLButtonElement | undefined = $state();

  // « Rouvrir la page » leaves the screen until the new page is open: the focus moves on first.
  function reopen(): void {
    if (working) return;
    stop?.focus();
    onreopen();
  }
</script>

<Spinner text={signingIn ? texts.connections.authorizingHint : texts.connections.connecting} {reducedMotion} />
{#if signingIn}
  <p>{texts.connections.dialog.pageOpened(who)}</p>
{/if}
<Actions>
  {#if signingIn}
    <Button aria-disabled={working} onclick={reopen}>{texts.connections.dialog.reopen}</Button>
  {/if}
  <Button bind:ref={stop} onclick={oncancel}>{texts.connections.cancel}</Button>
</Actions>

<style>
  p {
    margin: 0;
    font-size: var(--text-small);
    color: var(--color-text-soft);
  }
</style>
