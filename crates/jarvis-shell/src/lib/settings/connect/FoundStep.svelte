<script lang="ts">
  // The server a search found (ADR-0238): its address, where it was found and
  // whether it is the service's own, before its rights. Another one than the
  // service's is shown with a warning.
  import { texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import type { Service } from "../connections";
  import Actions from "./Actions.svelte";
  import Message from "../../ui/Message.svelte";
  import Facts from "./Facts.svelte";
  import { factsOf, foundHeader, isOfficial, knownHeader } from "./server";
  import ServiceHeader from "./ServiceHeader.svelte";

  let {
    service,
    name,
    onproceed,
    onanother,
  }: {
    service: Service;
    /** The service's name as typed. */
    name: string;
    onproceed: () => void;
    onanother: () => void;
  } = $props();

  const dialog = texts.connections.dialog;
  const official = $derived(isOfficial(service));
</script>

{#if service.kind === "known"}
  <ServiceHeader {...knownHeader(service.entry)} />
  <Facts {...factsOf(service, name)} foundIn={dialog.origins.catalogue} />
{:else if service.kind === "found"}
  <ServiceHeader {...foundHeader(service.server, name)} />
  {#if !official}
    <Message boxed tone="wait" role="alert" advice={dialog.unofficialAdvice}>{dialog.beforeContinuing}</Message>
  {/if}
  <Facts {...factsOf(service, name)} />
{/if}
<Actions>
  <Button variant={official ? "primary" : "warning"} onclick={onproceed}>
    {official ? dialog.proceed : dialog.proceedAnyway}
  </Button>
  <Button onclick={onanother}>{dialog.searchOther}</Button>
</Actions>
