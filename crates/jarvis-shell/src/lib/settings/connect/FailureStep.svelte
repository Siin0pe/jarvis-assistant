<script lang="ts">
  // A service that could not be connected: what happened, what to do, and
  // « Réessayer » when trying again can help, else another service.
  import { texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import Actions from "./Actions.svelte";
  import Message from "../../ui/Message.svelte";

  let {
    title,
    advice,
    onretry = null,
    onanother = null,
    anotherLabel = texts.connections.dialog.another,
    onclose,
  }: {
    title: string;
    advice: string;
    onretry?: (() => void) | null;
    onanother?: (() => void) | null;
    anotherLabel?: string;
    onclose: () => void;
  } = $props();
</script>

<Message boxed tone="error" role="alert" {advice}>{title}</Message>
<Actions>
  {#if onretry !== null}
    <Button variant="primary" onclick={onretry}>
      {texts.connections.retry}
    </Button>
  {/if}
  {#if onanother !== null}
    <Button variant={onretry === null ? "primary" : "secondary"} onclick={onanother}>{anotherLabel}</Button>
  {/if}
  <Button onclick={onclose}>{texts.connections.dialog.close}</Button>
</Actions>
