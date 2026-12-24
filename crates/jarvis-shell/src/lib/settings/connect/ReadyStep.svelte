<script lang="ts">
  // The last step: the service is connected, with how many tools it gave.
  import { texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import Actions from "./Actions.svelte";

  let { tools, onfinish }: { tools: number; onfinish: () => void } = $props();
  const id = $props.id();
</script>

<p {id} role="status">{texts.connections.dialog.connectedTools(tools)}</p>
<Actions>
  <Button variant="primary" aria-describedby={id} onclick={onfinish}>{texts.connections.dialog.finish}</Button>
</Actions>

<style>
  p {
    margin: 0;
    color: var(--color-success);
  }
</style>
