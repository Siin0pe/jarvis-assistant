<script lang="ts">
  // One connection's page in « Fonctions » (ADR-0102), laid out as a
  // function's page: its name, publisher, address and state; what can
  // be done from that state (se connecter, réessayer, se reconnecter, se
  // déconnecter, retirer, the last after a question); then, connected, its
  // tools with their permission, as a plugin's are set (ADR-0084).
  import type { ConnectionInfo } from "../protocol/ConnectionInfo";
  import type { PermissionSettings } from "../protocol/PermissionSettings";
  import type { ToolPolicy } from "../protocol/ToolPolicy";
  import { texts } from "../texts";
  import type { ToolLevel } from "../texts/plugins";
  import Button from "../ui/Button.svelte";
  import { connectionLine, connectionTools, isConnected, isPending, manyToolsWarning } from "./connections";
  import ToolList from "./ToolList.svelte";

  let {
    info,
    sending,
    refusal,
    confirmingRemove,
    settings,
    permissionsFailed,
    busy,
    notice,
    onconnect,
    onreconnect,
    ondisconnect,
    onremove,
    onconfirmremove,
    oncancelremove,
    onlevel,
    onallask,
    onretry,
  }: {
    /** The connection and its last state. */
    info: ConnectionInfo;
    /** A command about it is on its way to the core. */
    sending: boolean;
    /** Why the last command was refused. */
    refusal: string | null;
    /** Its removal waits for the user's answer. */
    confirmingRemove: boolean;
    settings: PermissionSettings | null;
    permissionsFailed: boolean;
    /** A permission change is on its way. */
    busy: boolean;
    notice: { text: string; problem: boolean } | null;
    onconnect: () => void;
    onreconnect: () => void;
    ondisconnect: () => void;
    onremove: () => void;
    onconfirmremove: () => void;
    oncancelremove: () => void;
    onlevel: (policy: ToolPolicy, wanted: ToolLevel) => void;
    onallask: (policies: ToolPolicy[]) => void;
    onretry: () => void;
  } = $props();

  const connection = $derived(info.connection);
  const publisher = $derived(connection.kind === "online" ? connection.publisher : null);
  const address = $derived(connection.kind === "online" ? connection.url : connection.command);
  const line = $derived(connectionLine(info.state, connection.kind === "local"));
  const connected = $derived(isConnected(info.state));
  const pending = $derived(isPending(info.state));
  const tools = $derived(connectionTools(info.state));
  const manyTools = $derived(manyToolsWarning(tools, settings));
  const id = $props.id();

  /** Runs `action` unless a command is already on its way. */
  function act(action: () => void): () => void {
    return () => {
      if (!sending) action();
    };
  }
</script>

<section class="card" aria-labelledby="{id}-name">
  <div class="head">
    <h3 id="{id}-name">{connection.name}</h3>
    {#if publisher !== null}
      <p class="description">{texts.connections.publisher(publisher)}</p>
    {/if}
    <p class="meta">{texts.connections.tag} · <span class:problem={line.problem} role="status">{line.text}</span></p>
  </div>
  <dl class="address">
    <dt>{connection.kind === "online" ? texts.connections.address : texts.connections.local.program}</dt>
    <dd>{address}</dd>
  </dl>
  {#if info.state.status === "authorizing"}
    <p class="hint">{texts.connections.authorizingHint}</p>
  {/if}
  <div class="actions">
    {#if connected}
      <Button size="compact" aria-disabled={sending} onclick={act(onreconnect)}>{texts.connections.reconnect}</Button>
      <Button size="compact" aria-disabled={sending} onclick={act(ondisconnect)}>
        {texts.connections.disconnect}
      </Button>
    {:else if pending}
      <Button size="compact" aria-disabled={sending} onclick={act(ondisconnect)}>{texts.connections.cancel}</Button>
    {:else}
      <Button variant="primary" size="compact" aria-disabled={sending} onclick={act(onconnect)}>
        {info.state.status === "failed" ? texts.connections.retry : texts.connections.connect}
      </Button>
    {/if}
    <Button variant="danger" size="compact" aria-disabled={sending} onclick={act(onremove)}>
      {texts.connections.remove}
    </Button>
  </div>
  {#if confirmingRemove}
    <div class="confirm" role="alert">
      <p>{texts.connections.confirmRemove(connection.name)}</p>
      <div class="confirm-actions">
        <Button variant="warning" onclick={onconfirmremove}>{texts.connections.remove}</Button>
        <Button onclick={oncancelremove}>{texts.connections.cancel}</Button>
      </div>
    </div>
  {/if}
  <p class="refusal" role="status">{refusal ?? ""}</p>

  <h4>{texts.functions.tabs.tools}</h4>
  {#if connected}
    {#if manyTools !== null}
      <p class="note" role="status">{manyTools}</p>
    {/if}
    <ToolList {tools} {settings} {permissionsFailed} {busy} {notice} {onlevel} {onallask} {onretry} />
  {:else}
    <p class="note">{texts.connections.toolsLater}</p>
  {/if}
</section>

<style>
  .head {
    padding-bottom: var(--space-16);
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  h3,
  h4,
  p,
  dl,
  dd {
    margin: 0;
  }

  h3 {
    font-size: var(--text-heading);
    font-weight: var(--weight-semibold);
    line-height: var(--leading-title);
  }

  .description {
    margin-top: var(--space-4);
    font-size: var(--text-body);
    line-height: var(--leading-body);
    color: var(--color-text-soft);
  }

  .meta {
    margin-top: var(--space-4);
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .address {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: var(--space-12);
    padding-top: var(--space-16);
    font-size: var(--text-small);
  }

  .address dt {
    color: var(--color-text-muted);
  }

  .address dd {
    color: var(--color-text-soft);
    overflow-wrap: anywhere;
  }

  .hint {
    padding-top: var(--space-8);
    font-size: var(--text-small);
    color: var(--color-accent);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8);
    padding-top: var(--space-16);
  }

  .confirm {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8) var(--space-16);
    align-items: center;
    justify-content: space-between;
    margin-top: var(--space-16);
    padding: var(--space-12) var(--space-16);
    border: var(--stroke-hairline) solid var(--color-line);
    border-left-color: var(--color-warning);
    border-radius: var(--radius);
    font-size: var(--text-small);
  }

  .confirm-actions {
    display: flex;
    gap: var(--space-8);
  }

  .refusal {
    font-size: var(--text-small);
    color: var(--color-danger);
  }

  .refusal:not(:empty) {
    padding-top: var(--space-8);
  }

  h4 {
    margin: var(--space-24) 0 var(--space-8);
    font-size: var(--text-body);
    font-weight: var(--weight-semibold);
  }

  .note {
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .problem {
    color: var(--color-danger);
  }
</style>
