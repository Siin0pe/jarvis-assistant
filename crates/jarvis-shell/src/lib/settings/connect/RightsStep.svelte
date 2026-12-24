<script lang="ts">
  // The second step: what Jarvis will read and do, before anything is
  // recorded. A server given by its address says its sign-in service and,
  // when it gives them, the rights it asks (ADR-0103); its name can change.
  // One a search found keeps the service's name, and how far to trust it.
  import { texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import TextField from "../../ui/TextField.svelte";
  import { NAME_MAX, type Service } from "../connections";
  import Actions from "./Actions.svelte";
  import AlertBox from "./AlertBox.svelte";
  import Facts from "./Facts.svelte";
  import { serverAccount, serverTag } from "./server";
  import ServiceHeader from "./ServiceHeader.svelte";

  let {
    service,
    name = $bindable(""),
    working,
    problem,
    onconnect,
    onback,
  }: {
    service: Service;
    /** The name of a server not in the catalogue. */
    name?: string;
    /** The connection is being recorded. */
    working: boolean;
    /** Why it could not be. */
    problem: string | null;
    onconnect: () => void;
    onback: () => void;
  } = $props();

  const dialog = texts.connections.dialog;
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
{:else if service.found !== null}
  <ServiceHeader
    service={null}
    {name}
    letter={name.charAt(0)}
    tag={serverTag(service.found)}
    trusted={service.found.official}
    warned={!service.found.official}
  />
  <div class="can">
    <div>
      <h3>{dialog.opens}</h3>
      <p>{service.proposal.account ? dialog.opensText : dialog.opensWithoutAccount}</p>
    </div>
  </div>
{:else}
  <ServiceHeader service={null} name={name.trim() || service.url} tag={dialog.typed} />
  <div class="can">
    <div>
      <h3>{dialog.opens}</h3>
      <p>{service.proposal.account ? dialog.opensText : dialog.opensWithoutAccount}</p>
    </div>
  </div>
  <TextField label={dialog.name} showLabel maxlength={NAME_MAX} bind:value={name} {onkeydown} />
{/if}
{#if service.kind === "known"}
  <Facts url={service.entry.url} account={dialog.yourAccount(service.entry.publisher)} />
{:else if service.found !== null}
  <Facts
    url={service.url}
    foundIn={dialog.origins[service.found.origin]}
    account={serverAccount(service.proposal, name)}
  />
{:else}
  <Facts url={service.url} account={service.proposal.signIn} scopes={service.proposal.scopes} />
{/if}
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
  ul {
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
</style>
