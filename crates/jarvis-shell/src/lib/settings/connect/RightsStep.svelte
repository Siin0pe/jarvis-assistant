<script lang="ts">
  // The second step: what Jarvis will read and do, before anything is
  // recorded. A server given by its address says its sign-in service and,
  // when it gives them, the rights it asks (ADR-0103); its name can change.
  import type { CatalogueEntry } from "../../protocol/CatalogueEntry";
  import { texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import TextField from "../../ui/TextField.svelte";
  import type { Proposal } from "../connections";
  import Actions from "./Actions.svelte";
  import AlertBox from "./AlertBox.svelte";
  import ServiceHeader from "./ServiceHeader.svelte";

  let {
    service,
    name = $bindable(""),
    working,
    problem,
    onconnect,
    onback,
  }: {
    service: { kind: "known"; entry: CatalogueEntry } | { kind: "typed"; url: string; proposal: Proposal };
    /** The name of a server given by its address. */
    name?: string;
    /** The connection is being recorded. */
    working: boolean;
    /** Why it could not be. */
    problem: string | null;
    onconnect: () => void;
    onback: () => void;
  } = $props();

  const dialog = texts.connections.dialog;
  const url = $derived(service.kind === "known" ? service.entry.url : service.url);
  const blocked = $derived(working || (service.kind === "typed" && name.trim() === ""));

  function onkeydown(event: KeyboardEvent): void {
    if (event.key !== "Enter" || event.isComposing) return;
    event.preventDefault();
    if (!blocked) onconnect();
  }
</script>

{#if service.kind === "known"}
  <ServiceHeader
    service={service.entry.id}
    name={service.entry.name}
    tag={dialog.knownBy(service.entry.publisher)}
    trusted
  />
  <div class="can">
    <div>
      <h3>{dialog.jarvisReads}</h3>
      <ul>
        {#each service.entry.reads as one (one)}
          <li>{texts.connections.reading[one]}</li>
        {/each}
      </ul>
    </div>
    <div>
      <h3>{dialog.withApproval}</h3>
      <ul>
        {#each service.entry.changes as one (one)}
          <li>{texts.connections.changing[one]}</li>
        {/each}
      </ul>
    </div>
  </div>
{:else}
  <ServiceHeader service={null} name={name.trim() || url} tag={dialog.typed} />
  <div class="can">
    <div>
      <h3>{dialog.opens}</h3>
      <p>{dialog.opensText}</p>
    </div>
  </div>
  <TextField label={dialog.name} showLabel maxlength={80} bind:value={name} {onkeydown} />
{/if}
<dl>
  <dt>{texts.connections.address}</dt>
  <dd>{url}</dd>
  <dt>{dialog.signIn}</dt>
  <dd>{service.kind === "known" ? dialog.yourAccount(service.entry.publisher) : service.proposal.signIn}</dd>
  {#if service.kind === "typed" && service.proposal.scopes !== null}
    <dt>{dialog.scopes}</dt>
    <dd>{service.proposal.scopes}</dd>
  {/if}
</dl>
{#if problem !== null}
  <AlertBox title={problem} />
{/if}
<Actions>
  <Button variant="primary" aria-disabled={blocked} onclick={() => !blocked && onconnect()}>
    {working ? dialog.adding : texts.connections.connect}
  </Button>
  <Button aria-disabled={working} onclick={() => !working && onback()}>{dialog.back}</Button>
</Actions>

<style>
  h3,
  p,
  ul,
  dl,
  dd {
    margin: 0;
  }

  .can {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
    gap: var(--space-16);
    padding: var(--space-14) 0;
    border-block: var(--stroke-hairline) solid var(--color-line-faint);
    font-size: var(--text-small);
    color: var(--color-text-soft);
  }

  h3 {
    margin-bottom: var(--space-6);
    font-family: var(--font-condensed);
    font-size: var(--text-body);
    font-weight: var(--weight-semibold);
    color: var(--color-accent);
  }

  ul {
    padding: 0;
    list-style: none;
  }

  dl {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: var(--space-8) var(--space-16);
    font-size: var(--text-small);
  }

  dt {
    color: var(--color-text-muted);
  }

  dd {
    color: var(--color-text-soft);
    overflow-wrap: anywhere;
  }
</style>
