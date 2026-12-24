<script lang="ts">
  // A service that could not be connected: what happened, what to do, and
  // « Réessayer » when trying again can help, else another service.
  import { texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import Actions from "./Actions.svelte";
  import AlertBox from "./AlertBox.svelte";

  let {
    title,
    advice,
    working = false,
    onretry = null,
    onanother = null,
    onclose,
  }: {
    title: string;
    advice: string;
    working?: boolean;
    onretry?: (() => void) | null;
    onanother?: (() => void) | null;
    onclose: () => void;
  } = $props();
</script>

<AlertBox {title} {advice} />
<Actions>
  {#if onretry !== null}
    <Button variant="primary" aria-disabled={working} onclick={() => !working && onretry()}>
      {texts.connections.retry}
    </Button>
  {/if}
  {#if onanother !== null}
    <Button variant="primary" onclick={onanother}>{texts.connections.dialog.another}</Button>
  {/if}
  <Button onclick={onclose}>{texts.connections.dialog.close}</Button>
</Actions>
