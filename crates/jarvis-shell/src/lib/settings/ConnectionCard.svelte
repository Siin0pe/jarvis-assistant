<script lang="ts">
  // One connection's page in « Fonctions » (ADR-0102), the panel of a
  // plugin's page: its mark, name, publisher, address and state; what can
  // be done from that state (se connecter, réessayer, se reconnecter, se
  // déconnecter, retirer, the last after a question); then, connected, its
  // tools with their permission, as a plugin's are set (ADR-0084).
  import type { ConnectionInfo } from "../protocol/ConnectionInfo";
  import type { PermissionSettings } from "../protocol/PermissionSettings";
  import type { ToolPolicy } from "../protocol/ToolPolicy";
  import { texts } from "../texts";
  import type { ToolLevel } from "../texts/plugins";
  import Button from "../ui/Button.svelte";
  import Corners from "../ui/Corners.svelte";
  import { connectionLine, connectionTools, isConnected, isPending } from "./connections";
  import FunctionTile from "./FunctionTile.svelte";
  import ToolTable from "./ToolTable.svelte";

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
  const line = $derived(connectionLine(info.state));
  const connected = $derived(isConnected(info.state));
  const pending = $derived(isPending(info.state));
  const tools = $derived(connectionTools(info.state));
  const id = $props.id();

  /** Runs `action` unless a command is already on its way. */
  function act(action: () => void): () => void {
    return () => {
      if (!sending) action();
    };
  }
</script>

<section class="card" aria-labelledby="{id}-name">
  <Corners />
  <div class="head">
    <FunctionTile name={connection.name} on={connected} problem={line.problem} size="large" />
    <div class="text">
      <h3 id="{id}-name">{connection.name}</h3>
      {#if connection.publisher !== null}
        <p class="description">{texts.connections.publisher(connection.publisher)}</p>
      {/if}
      <p class="meta">
        <span class="tag">{texts.connections.tag}</span>
        <span class:problem={line.problem} role="status">{line.text}</span>
      </p>
    </div>
  </div>
  <dl class="address">
    <dt>{texts.connections.address}</dt>
    <dd>{connection.url}</dd>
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

  <h4 class="section-title text-section">{texts.functions.tabs.tools(tools.length)}</h4>
  <div class="pane">
    {#if connected}
      <ToolTable {tools} {settings} {permissionsFailed} {busy} {notice} {onlevel} {onallask} {onretry} />
    {:else}
      <p class="note">{texts.connections.toolsLater}</p>
    {/if}
  </div>
</section>

<style>
  .card {
    position: relative;
    background: var(--color-panel-glass);
    border: var(--stroke-hairline) solid var(--color-line-faint);
    box-shadow: var(--shadow-glow);
  }

  .head {
    display: grid;
    grid-template-columns: 48px minmax(0, 1fr);
    gap: var(--space-16);
    align-items: center;
    padding: var(--space-24) var(--space-24) 0;
  }

  h3,
  h4,
  p,
  dl,
  dd {
    margin: 0;
  }

  h3 {
    font-family: var(--font-condensed);
    font-size: var(--text-title);
    font-weight: var(--weight-semibold);
    line-height: var(--leading-tight);
    letter-spacing: var(--tracking-title);
  }

  .description {
    margin-top: var(--space-6);
    font-size: var(--text-body);
    line-height: var(--leading-body);
    color: var(--color-text-soft);
  }

  .meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-6) var(--space-14);
    margin-top: var(--space-8);
    font-family: var(--font-condensed);
    font-size: var(--text-caption);
    letter-spacing: var(--tracking-condensed);
    color: var(--color-text-muted);
  }

  .tag {
    padding: 1px var(--space-6);
    border: var(--stroke-hairline) solid var(--color-line);
    color: var(--color-accent);
  }

  .address {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: var(--space-12);
    padding: var(--space-16) var(--space-24) 0;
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
    padding: var(--space-10) var(--space-24) 0;
    font-size: var(--text-small);
    color: var(--color-accent);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8);
    padding: var(--space-16) var(--space-24) 0;
  }

  .confirm {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-10) var(--space-16);
    align-items: center;
    justify-content: space-between;
    margin: var(--space-16) var(--space-24) 0;
    padding: var(--space-12) var(--space-16);
    border: var(--stroke-hairline) solid var(--color-line);
    border-left-color: var(--color-warning);
    font-size: var(--text-small);
  }

  .confirm-actions {
    display: flex;
    gap: var(--space-8);
  }

  .refusal {
    padding: 0 var(--space-24);
    font-size: var(--text-small);
    color: var(--color-danger);
  }

  .refusal:not(:empty) {
    padding-top: var(--space-10);
  }

  .section-title {
    padding: var(--space-20) var(--space-24) 0;
    line-height: var(--leading-title);
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
    margin-top: var(--space-20);
  }

  .pane {
    padding: var(--space-8) var(--space-24) var(--space-24);
  }

  .note {
    margin: var(--space-16) 0 var(--space-8);
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .problem {
    color: var(--color-danger);
  }
</style>
