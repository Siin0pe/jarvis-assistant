<script lang="ts">
  // The window that adds a connection (ADR-0102): the address of a server
  // online, read with `connection.inspect` so the user sees who signs them
  // in and what it asks before anything is recorded; then a name and a
  // publisher, `connection.add` and `connection.connect`, after which the
  // window follows the connection's state (the sign-in in the browser,
  // connected, refused, expired) and offers to try again. The servers of
  // the catalogue come first, each linked in one click. Mounted while
  // open: it opens modal, and gives the focus back when it goes.
  import type { Send } from "../bridge/send";
  import type { CatalogueEntry } from "../protocol/CatalogueEntry";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { ConnectionId } from "../protocol/ConnectionId";
  import type { ConnectionInfo } from "../protocol/ConnectionInfo";
  import type { ConnectionState } from "../protocol/ConnectionState";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import Corners from "../ui/Corners.svelte";
  import TextField from "../ui/TextField.svelte";
  import CatalogueList from "./CatalogueList.svelte";
  import {
    connectionLine,
    connectionRefusal,
    proposal,
    proposedName,
    typedAddress,
    type Proposal,
  } from "./connections";

  let {
    connections,
    send,
    onadded,
    onclose,
  }: {
    /** Each connection's last state, by id, as the store holds them. */
    connections: Readonly<Record<ConnectionId, ConnectionState | null>>;
    send: Send;
    /** A connection was recorded: the page lists it and shows it. */
    onadded: (info: ConnectionInfo) => void;
    onclose: () => void;
  } = $props();

  type Step =
    | { kind: "address" }
    | { kind: "proposal"; url: string; proposal: Proposal }
    | { kind: "follow"; added: ConnectionInfo };

  let step = $state<Step>({ kind: "address" });
  let address = $state("");
  let name = $state("");
  let publisher = $state("");
  let known = $state.raw<readonly CatalogueEntry[]>([]);
  let working = $state(false);
  let problem = $state<string | null>(null);
  const id = $props.id();

  const followed = $derived(
    step.kind === "follow" ? (connections[step.added.connection.id] ?? step.added.state) : null,
  );

  function present(dialog: HTMLDialogElement) {
    const before = document.activeElement;
    dialog.showModal();
    return {
      destroy() {
        if (dialog.open) dialog.close();
        if (before instanceof HTMLElement && before.isConnected) before.focus({ preventScroll: true });
      },
    };
  }

  function oncancel(event: Event): void {
    event.preventDefault();
    onclose();
  }

  /** Sends `command`; `null` when it never reached the core. */
  async function ask(command: Parameters<Send>[0]): Promise<CommandOutcome | null> {
    try {
      return await send(command);
    } catch {
      return null;
    }
  }

  async function read(): Promise<void> {
    if (working) return;
    const url = typedAddress(address);
    if (url === null) {
      problem = texts.connections.dialog.badUrl;
      return;
    }
    working = true;
    problem = null;
    const outcome = await ask({ type: "connection.inspect", url });
    working = false;
    if (outcome === null) problem = texts.connections.refused.unreachable;
    else if (outcome.status === "rejected") problem = connectionRefusal(outcome.error);
    else if (outcome.status === "connection_metadata") {
      name = proposedName(outcome.metadata.url);
      step = { kind: "proposal", url: outcome.metadata.url, proposal: proposal(outcome.metadata) };
    } else problem = texts.connections.refused.other;
  }

  // Without the catalogue the window still adds a server by its address.
  void ask({ type: "connection.catalogue" }).then((outcome) => {
    if (outcome?.status === "connection_catalogue") known = outcome.entries;
  });

  async function addTyped(url: string): Promise<void> {
    if (name.trim() === "") return;
    await add(name.trim(), url, publisher.trim() === "" ? null : publisher.trim());
  }

  async function add(name: string, url: string, publisher: string | null): Promise<void> {
    if (working) return;
    working = true;
    problem = null;
    const outcome = await ask({ type: "connection.add", name, url, publisher });
    if (outcome === null || outcome.status !== "connection") {
      working = false;
      problem = outcome === null ? texts.connections.refused.unreachable : refusalOf(outcome);
      return;
    }
    onadded(outcome.connection);
    step = { kind: "follow", added: outcome.connection };
    working = false;
    await connect(outcome.connection.connection.id);
  }

  async function connect(connectionId: ConnectionId): Promise<void> {
    if (working) return;
    working = true;
    problem = null;
    const outcome = await ask({ type: "connection.connect", connectionId });
    working = false;
    if (outcome === null) problem = texts.connections.refused.unreachable;
    else if (outcome.status === "rejected") problem = connectionRefusal(outcome.error);
  }

  function refusalOf(outcome: CommandOutcome): string {
    return outcome.status === "rejected" ? connectionRefusal(outcome.error) : texts.connections.refused.other;
  }

  function onenter(event: KeyboardEvent, action: () => void): void {
    if (event.key === "Enter" && !event.isComposing) {
      event.preventDefault();
      action();
    }
  }
</script>

<dialog class="window" aria-labelledby="{id}-title" use:present {oncancel}>
  <Corners />
  <h2 id="{id}-title" class="text-section">{texts.connections.dialog.title}</h2>

  {#if step.kind === "address"}
    {#if known.length > 0}
      <CatalogueList entries={known} {working} onlink={(entry) => void add(entry.name, entry.url, entry.publisher)} />
      <h3 class="text-label">{texts.connections.dialog.other}</h3>
    {/if}
    <TextField
      label={texts.connections.dialog.url}
      showLabel
      placeholder={texts.connections.dialog.urlPlaceholder}
      autocomplete="off"
      spellcheck={false}
      bind:value={address}
      onkeydown={(event) => onenter(event, () => void read())}
    />
    <div class="actions">
      <Button variant="primary" aria-disabled={working} onclick={() => void read()}>
        {working ? texts.connections.dialog.reading : texts.connections.dialog.read}
      </Button>
      <Button onclick={onclose}>{texts.connections.cancel}</Button>
    </div>
  {:else if step.kind === "proposal"}
    {@const url = step.url}
    <dl class="facts">
      <dt>{texts.connections.address}</dt>
      <dd>{url}</dd>
      <dt>{texts.connections.dialog.signIn}</dt>
      <dd>{step.proposal.signIn}</dd>
      <dt>{texts.connections.dialog.scopes}</dt>
      <dd>{step.proposal.scopes}</dd>
    </dl>
    {#if step.proposal.unsupported}
      <p class="problem">{texts.connections.failures.authorization_unsupported}</p>
    {:else}
      <TextField
        label={texts.connections.dialog.name}
        showLabel
        maxlength={80}
        bind:value={name}
        onkeydown={(event) => onenter(event, () => void addTyped(url))}
      />
      <TextField
        label={texts.connections.dialog.publisher}
        showLabel
        maxlength={80}
        bind:value={publisher}
        onkeydown={(event) => onenter(event, () => void addTyped(url))}
      />
    {/if}
    <div class="actions">
      {#if !step.proposal.unsupported}
        <Button
          variant="primary"
          aria-disabled={working || name.trim() === ""}
          onclick={() => void addTyped(url)}
        >
          {working ? texts.connections.dialog.adding : texts.connections.dialog.addAndConnect}
        </Button>
      {/if}
      <Button onclick={onclose}>{texts.connections.cancel}</Button>
    </div>
  {:else if followed !== null}
    {@const line = connectionLine(followed)}
    {@const connectionId = step.added.connection.id}
    <p class="name">{step.added.connection.name}</p>
    <p class:problem={line.problem} role="status">
      {followed.status === "connected" ? texts.connections.dialog.connectedTools(followed.tools.length) : line.text}
    </p>
    {#if followed.status === "authorizing"}
      <p class="hint">{texts.connections.authorizingHint}</p>
    {/if}
    <div class="actions">
      {#if followed.status === "failed" || followed.status === "disconnected"}
        <Button variant="primary" aria-disabled={working} onclick={() => void connect(connectionId)}>
          {texts.connections.retry}
        </Button>
      {/if}
      <Button variant={followed.status === "connected" ? "primary" : "secondary"} onclick={onclose}>
        {followed.status === "connected" ? texts.connections.dialog.finish : texts.connections.dialog.close}
      </Button>
    </div>
  {/if}
  <p class="problem" role="alert">{problem ?? ""}</p>
</dialog>

<style>
  .window {
    position: fixed;
    box-sizing: border-box;
    width: min(520px, calc(100vw - 2 * var(--space-24)));
    max-height: calc(100vh - 2 * var(--space-24));
    overflow: auto;
    padding: var(--space-24);
    color: var(--color-text);
    background: var(--color-panel-glass);
    border: var(--stroke-hairline) solid var(--color-line);
    box-shadow: var(--shadow-glow);
  }

  .window::backdrop {
    background: var(--color-scrim);
  }

  .window[open] {
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
  }

  h2,
  h3,
  p,
  dl,
  dd {
    margin: 0;
  }

  h2 {
    line-height: var(--leading-title);
  }

  .facts {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: var(--space-8) var(--space-16);
    font-size: var(--text-small);
  }

  .facts dt {
    color: var(--color-text-muted);
  }

  .facts dd {
    color: var(--color-text-soft);
    overflow-wrap: anywhere;
  }

  .name {
    font-family: var(--font-condensed);
    font-size: var(--text-heading);
    font-weight: var(--weight-semibold);
  }

  .hint {
    font-size: var(--text-small);
    color: var(--color-accent);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8);
  }

  .problem {
    font-size: var(--text-small);
    color: var(--color-danger);
  }

  .problem:empty {
    display: none;
  }
</style>
