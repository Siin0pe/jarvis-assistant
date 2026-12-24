<script lang="ts">
  // A service already among the connections: the way to its page.
  import type { CatalogueId } from "../../protocol/CatalogueId";
  import { texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import Actions from "./Actions.svelte";
  import ServiceHeader from "./ServiceHeader.svelte";

  let {
    service,
    name,
    connected,
    onshow,
    onanother,
  }: {
    service: CatalogueId | null;
    name: string;
    connected: boolean;
    onshow: () => void;
    onanother: () => void;
  } = $props();
</script>

<ServiceHeader
  {service}
  {name}
  tag={connected ? texts.connections.dialog.addedConnected : texts.connections.dialog.addedAlready}
  trusted
/>
<p>{texts.connections.dialog.addedHint}</p>
<Actions>
  <Button variant="primary" onclick={onshow}>{texts.connections.dialog.seePage}</Button>
  <Button onclick={onanother}>{texts.connections.dialog.another}</Button>
</Actions>

<style>
  p {
    margin: 0;
    font-size: var(--text-small);
    color: var(--color-text-soft);
  }
</style>
