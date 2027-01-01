<script lang="ts">
  // A service's icon and name, and how far to trust its server.
  import Message from "../../ui/Message.svelte";
  import Row from "../../ui/Row.svelte";
  import ServiceIcon from "./ServiceIcon.svelte";

  let {
    icon,
    name,
    tag = null,
    trusted = false,
    warned = false,
    letter,
  }: {
    icon: string | null;
    name: string;
    tag?: string | null;
    trusted?: boolean;
    warned?: boolean;
    letter?: string;
  } = $props();
</script>

{#snippet drawn()}
  <ServiceIcon {icon} {letter} />
{/snippet}

<Row title={name} lead={drawn}>
  {#if tag !== null}
    <Message as="span" tone={warned ? "wait" : trusted ? "ok" : "neutral"} class="tag">{tag}</Message>
  {/if}
</Row>
