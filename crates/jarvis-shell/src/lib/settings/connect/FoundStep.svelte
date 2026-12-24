<script lang="ts">
  // The server a search found (ADR-0140): its address, where it was found and
  // whether it is the service's own, before its rights. Another one than the
  // service's is shown with a warning.
  import { texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import type { Service } from "../connections";
  import Actions from "./Actions.svelte";
  import AlertBox from "./AlertBox.svelte";
  import Facts from "./Facts.svelte";
  import { factsOf, foundHeader, isOfficial } from "./server";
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
  <ServiceHeader
    service={service.entry.id}
    name={service.entry.name}
    tag={dialog.knownBy(service.entry.publisher)}
    trusted
  />
  <Facts {...factsOf(service, name)} foundIn={dialog.origins.catalogue} />
{:else if service.found !== null}
  <ServiceHeader {...foundHeader(service.found, name)} />
  <Facts {...factsOf(service, name)} />
{/if}
{#if !official}
  <AlertBox title={dialog.beforeContinuing} advice={dialog.unofficialAdvice} warning />
{/if}
<Actions>
  <Button variant={official ? "primary" : "warning"} onclick={onproceed}>
    {official ? dialog.proceed : dialog.proceedAnyway}
  </Button>
  <Button onclick={onanother}>{dialog.searchOther}</Button>
</Actions>
