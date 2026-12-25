<script lang="ts">
  // « Fonctions »: under the page's title, what the page is for and how
  // many functions are on; the installed plugins of `plugin.list` on the
  // left, each with its state and its switch (`plugin.enable`,
  // `plugin.disable`), and the chosen one's page on the right: its switch
  // again, its accesses, its tools with their permission and its own
  // settings. Everything shown of a plugin comes from its manifest and its
  // state. A tool's permission is a rule of `permission.settings`, sent
  // whole with `permission.update` on the core's revision (ADR-0084): only
  // the user changes it, here. Under a tool, its rules on one of its values
  // (`permissions.toml`), each taken off with « Retirer ». The core turns on
  // what a plugin needs with it, and off what needs a plugin
  // turned off (ADR-0095): the page says the first, and asks first for the
  // second. The connections of `connection.list` follow the plugins
  // (ADR-0102), each with its state from the store; « Ajouter une
  // connexion » opens the window that adds one, whose « Essayer » leaves for
  // the conversation.
  import { untrack } from "svelte";
  import type { Send } from "../bridge/send";
  import type { Navigator } from "../nav/navigator.svelte";
  import { FULLSCREEN } from "../nav/screen";
  import type { Command } from "../protocol/Command";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { ConnectionId } from "../protocol/ConnectionId";
  import type { ConnectionInfo } from "../protocol/ConnectionInfo";
  import type { PermissionSettings } from "../protocol/PermissionSettings";
  import type { PluginId } from "../protocol/PluginId";
  import type { PluginInfo } from "../protocol/PluginInfo";
  import type { PluginState } from "../protocol/PluginState";
  import type { ToolPolicy } from "../protocol/ToolPolicy";
  import type { HudState } from "../stores/hud";
  import { texts } from "../texts";
  import type { ToolLevel } from "../texts/plugins";
  import Button from "../ui/Button.svelte";
  import ConnectionCard from "./ConnectionCard.svelte";
  import ConnectionDialog from "./ConnectionDialog.svelte";
  import { connectionRefusal, current, isConnected } from "./connections";
  import FunctionCard from "./FunctionCard.svelte";
  import FunctionList from "./FunctionList.svelte";
  import { alsoOff, alsoOn, drawnState, isOn, pluginRefusal } from "./functions";
  import { accepted, refusalText, withoutRule } from "./permissions";
  import { allAsked, withLevel } from "./tools";

  let {
    hud,
    send,
    nav,
    opened,
  }: {
    hud: HudState;
    send: Send;
    nav: Pick<Navigator, "open">;
    /** The plugin whose page shows first, when the screen names one. */
    opened?: PluginId;
  } = $props();

  type Listed =
    | { kind: "loading" }
    | { kind: "missing" }
    | { kind: "failed" }
    | { kind: "ready"; plugins: PluginInfo[] };

  type Permissions = { kind: "loading" } | { kind: "failed" } | { kind: "ready"; settings: PermissionSettings };

  /** A switch the core accepted, until its next `plugin.state` replaces `seen`. */
  interface Asked {
    on: boolean;
    seen: PluginState | undefined;
  }

  let listed = $state<Listed>({ kind: "loading" });
  let permissions = $state<Permissions>({ kind: "loading" });
  let chosen = $state<PluginId | ConnectionId | null>(untrack(() => opened ?? null));
  /** The connections `connection.list` gave, and those added since. */
  let listedConnections = $state<ConnectionInfo[]>([]);
  /** Connection commands not yet answered, and the last refusal of each. */
  let connectionSending = $state<Record<ConnectionId, boolean>>({});
  let connectionRefusals = $state<Record<ConnectionId, string>>({});
  /** The connection whose removal waits for the user. */
  let removing = $state<ConnectionId | null>(null);
  /** The window that adds a connection is open. */
  let adding = $state(false);
  /** Switches moved and not yet answered. */
  let sending = $state<Record<PluginId, boolean>>({});
  let asked = $state<Record<PluginId, Asked>>({});
  let refusals = $state<Record<PluginId, string>>({});
  /** The plugin whose switch-off waits for the user: others on need it. */
  let confirming = $state<PluginId | null>(null);
  /** A permission change is on its way to the core. */
  let busy = $state(false);
  let notice: { text: string; problem: boolean } | null = $state(null);

  const plugins = $derived(listed.kind === "ready" ? listed.plugins : []);
  const connections = $derived(current(listedConnections, hud.connections));
  const onCount = $derived(
    plugins.filter((info) => onOf(info)).length + connections.filter((info) => isConnected(info.state)).length,
  );
  const selectedConnection = $derived(connections.find((info) => info.connection.id === chosen) ?? null);
  const selected = $derived(
    selectedConnection !== null
      ? null
      : (plugins.find((info) => info.manifest.plugin.id === chosen) ?? plugins[0] ?? null),
  );

  /** The plugin's state in the core: the last `plugin.state`, or the list's. */
  function coreState(info: PluginInfo): PluginState {
    return hud.plugins[info.manifest.plugin.id] ?? info.state;
  }

  /** The state the page draws: the core's, once it follows the switch. */
  function stateOf(info: PluginInfo): PluginState {
    return drawnState(coreState(info), onOf(info));
  }

  /** The switch's position: the move under way, then the accepted one, then the state. */
  function onOf(info: PluginInfo): boolean {
    const id = info.manifest.plugin.id;
    const answer = asked[id];
    return sending[id] ?? (answer !== undefined && answer.seen === hud.plugins[id] ? answer.on : isOn(coreState(info)));
  }

  async function load(): Promise<void> {
    listed = { kind: "loading" };
    try {
      const outcome = await send({ type: "plugin.list" });
      if (outcome.status === "plugins") listed = { kind: "ready", plugins: outcome.plugins };
      // `unavailable`: no service of this core handles `plugin.list`.
      else if (outcome.status === "rejected" && outcome.error.code === "unavailable") listed = { kind: "missing" };
      else listed = { kind: "failed" };
    } catch {
      listed = { kind: "failed" };
    }
  }

  /** Reads the connections; none when the core has no connection service. */
  async function loadConnections(): Promise<void> {
    try {
      const outcome = await send({ type: "connection.list" });
      if (outcome.status === "connections") listedConnections = outcome.connections;
    } catch {
      listedConnections = [];
    }
  }

  /** Sends a command about one connection, and keeps why it was refused. */
  async function onConnection(
    connectionId: ConnectionId,
    command: Extract<Command, { type: "connection.connect" | "connection.disconnect" | "connection.remove" }>,
  ): Promise<boolean> {
    connectionSending[connectionId] = true;
    delete connectionRefusals[connectionId];
    let outcome: CommandOutcome | null;
    try {
      outcome = await send(command);
    } catch {
      outcome = null;
    } finally {
      delete connectionSending[connectionId];
    }
    if (outcome === null) connectionRefusals[connectionId] = texts.connections.refused.unreachable;
    else if (outcome.status === "rejected") connectionRefusals[connectionId] = connectionRefusal(outcome.error);
    else return true;
    return false;
  }

  const connect = (connectionId: ConnectionId) => onConnection(connectionId, { type: "connection.connect", connectionId });
  const disconnect = (connectionId: ConnectionId) =>
    onConnection(connectionId, { type: "connection.disconnect", connectionId });

  /** Signs out, then in again: a new sign-in page, possibly another account. */
  async function reconnect(connectionId: ConnectionId): Promise<void> {
    if (await disconnect(connectionId)) await connect(connectionId);
  }

  async function remove(connectionId: ConnectionId): Promise<void> {
    removing = null;
    if (await onConnection(connectionId, { type: "connection.remove", connectionId })) {
      listedConnections = listedConnections.filter((info) => info.connection.id !== connectionId);
      if (chosen === connectionId) chosen = null;
    }
  }

  /** A connection the window recorded: listed, and its page shown. */
  function added(info: ConnectionInfo): void {
    listedConnections = [...listedConnections.filter((one) => one.connection.id !== info.connection.id), info];
    chosen = info.connection.id;
  }

  /** Shows a connection's page, reading the list again for one added since. */
  function shown(connectionId: ConnectionId): void {
    choose(connectionId);
    if (!listedConnections.some((info) => info.connection.id === connectionId)) void loadConnections();
  }

  /** Reads the permissions; `false` when they could not be read. */
  async function loadPermissions(): Promise<boolean> {
    try {
      const outcome = await send({ type: "permission.settings" });
      if (outcome.status !== "permission_settings") throw new Error(outcome.status);
      permissions = { kind: "ready", settings: outcome.settings };
      return true;
    } catch {
      if (permissions.kind !== "ready") permissions = { kind: "failed" };
      return false;
    }
  }

  /** A switch moved: turned off at once, unless plugins on need it. */
  function moved(info: PluginInfo, on: boolean): void {
    const id = info.manifest.plugin.id;
    if (!on && alsoOff(info, plugins, onOf).length > 0) {
      confirming = id;
      return;
    }
    void toggle(id, on);
  }

  async function toggle(pluginId: PluginId, on: boolean): Promise<void> {
    confirming = null;
    sending[pluginId] = on;
    delete refusals[pluginId];
    let outcome: CommandOutcome | null;
    try {
      outcome = await send({ type: on ? "plugin.enable" : "plugin.disable", pluginId });
    } catch {
      outcome = null;
    } finally {
      delete sending[pluginId];
    }
    if (outcome === null) refusals[pluginId] = texts.functions.refused.unreachable;
    else if (outcome.status === "rejected") refusals[pluginId] = pluginRefusal(outcome.error);
    else asked[pluginId] = { on, seen: hud.plugins[pluginId] };
  }

  /**
   * Sends the permissions `change` makes, whole, on the core's revision;
   * `true` once the core accepted them, then `done` is said.
   */
  async function update(
    change: (current: PermissionSettings) => PermissionSettings,
    done: string = texts.functions.saved,
  ): Promise<boolean> {
    if (busy || permissions.kind !== "ready") return false;
    const next = change(permissions.settings);
    busy = true;
    notice = null;
    try {
      let outcome: CommandOutcome;
      try {
        outcome = await send({ type: "permission.update", settings: next });
      } catch {
        notice = { text: texts.permissions.refused.unreachable, problem: true };
        return false;
      }
      if (outcome.status !== "rejected") {
        permissions = { kind: "ready", settings: accepted(next) };
        notice = { text: done, problem: false };
        return true;
      }
      if (outcome.error.code === "conflict" && (await loadPermissions())) {
        notice = { text: texts.permissions.refused.conflict, problem: true };
      } else {
        notice = { text: refusalText(outcome.error), problem: true };
      }
      return false;
    } finally {
      busy = false;
    }
  }

  /** A switch of the list moved: its function's page shows, to say what follows. */
  function switched(info: PluginInfo, on: boolean): void {
    choose(info.manifest.plugin.id);
    moved(info, on);
  }

  function choose(id: PluginId | ConnectionId): void {
    chosen = id;
    confirming = null;
    removing = null;
    notice = null;
  }

  void load();
  void loadConnections();
  void loadPermissions();
</script>

<div class="head">
  <p class="lead">{texts.functions.lead}</p>
  {#if listed.kind === "ready" && plugins.length + connections.length > 0}
    <p class="count">{texts.functions.count(onCount, plugins.length + connections.length)}</p>
  {/if}
</div>
{#if listed.kind === "loading"}
  <p class="note" role="status">{texts.functions.loading}</p>
{:else if listed.kind === "missing"}
  <p class="note">{texts.functions.missing}</p>
{:else if listed.kind === "failed"}
  <p class="note problem" role="alert">{texts.functions.loadFailed}</p>
  <Button onclick={() => void load()}>{texts.functions.retry}</Button>
{:else if plugins.length === 0 && connections.length === 0}
  <p class="note">{texts.functions.none}</p>
  <Button onclick={() => (adding = true)}>{texts.connections.add}</Button>
{:else}
  <div class="manager">
    <FunctionList
      {plugins}
      selected={selectedConnection?.connection.id ?? selected?.manifest.plugin.id ?? null}
      {connections}
      {stateOf}
      {onOf}
      switching={(id) => sending[id] !== undefined}
      onchoose={choose}
      onswitch={switched}
      onchooseconnection={choose}
      onadd={() => (adding = true)}
    />
    {#if selectedConnection !== null}
      {@const connectionId = selectedConnection.connection.id}
      <ConnectionCard
        info={selectedConnection}
        sending={connectionSending[connectionId] !== undefined}
        refusal={connectionRefusals[connectionId] ?? null}
        confirmingRemove={removing === connectionId}
        settings={permissions.kind === "ready" ? permissions.settings : null}
        permissionsFailed={permissions.kind === "failed"}
        {busy}
        {notice}
        onconnect={() => void connect(connectionId)}
        onreconnect={() => void reconnect(connectionId)}
        ondisconnect={() => void disconnect(connectionId)}
        onremove={() => (removing = connectionId)}
        onconfirmremove={() => void remove(connectionId)}
        oncancelremove={() => (removing = null)}
        onlevel={(policy: ToolPolicy, wanted: ToolLevel) => void update((s) => withLevel(s, policy, wanted))}
        onallask={(policies: ToolPolicy[]) => void update((s) => allAsked(s, policies))}
        onremoverule={(index: number, value: string) =>
          update((s) => withoutRule(s, index), texts.permissions.removed(value))}
        onretry={() => void loadPermissions()}
      />
    {:else if selected !== null}
      {@const id = selected.manifest.plugin.id}
      <FunctionCard
        info={selected}
        pluginState={stateOf(selected)}
        on={onOf(selected)}
        switching={sending[id] !== undefined}
        refusal={refusals[id] ?? null}
        alsoOn={alsoOn(selected, plugins, onOf)}
        neededBy={confirming === id ? alsoOff(selected, plugins, onOf) : null}
        settings={permissions.kind === "ready" ? permissions.settings : null}
        permissionsFailed={permissions.kind === "failed"}
        {busy}
        {notice}
        {send}
        ontoggle={(on) => moved(selected, on)}
        onconfirmoff={() => void toggle(id, false)}
        oncanceloff={() => (confirming = null)}
        onlevel={(policy: ToolPolicy, wanted: ToolLevel) => void update((s) => withLevel(s, policy, wanted))}
        onallask={(policies: ToolPolicy[]) => void update((s) => allAsked(s, policies))}
        onremoverule={(index: number, value: string) =>
          update((s) => withoutRule(s, index), texts.permissions.removed(value))}
        onretry={() => void loadPermissions()}
      />
    {/if}
  </div>
{/if}
{#if adding}
  <ConnectionDialog
    {connections}
    states={hud.connections}
    {send}
    reducedMotion={hud.settings?.reducedMotion}
    onadded={added}
    onshow={shown}
    onconversation={() => nav.open(FULLSCREEN)}
    onclose={() => (adding = false)}
  />
{/if}

<style>
  .head {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: baseline;
    gap: var(--space-8) var(--space-16);
    margin-top: var(--space-8);
  }

  .lead {
    max-width: 60ch;
    margin: 0;
    font-size: var(--text-body);
    line-height: var(--leading-body);
    color: var(--color-text-soft);
  }

  .count {
    margin: 0;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  /* The list, then the chosen function's page. */
  .manager {
    display: grid;
    grid-template-columns: minmax(260px, 0.8fr) minmax(0, 1.4fr);
    gap: var(--space-56);
    align-items: start;
    margin-top: var(--space-28);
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
