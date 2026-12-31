<script lang="ts">
  // « Fonctions »: under the page's title, what the page is for and how
  // many functions are on; the installed plugins of `plugin.list` on the
  // left, each with its state and its switch (`plugin.enable`,
  // `plugin.disable`), and the chosen one's page on the right: its switch
  // again, its accesses, its tools with their permission and its own
  // settings. Everything shown of a plugin comes from its manifest and its
  // state. A tool's permission is a rule of `permission.settings`, sent
  // whole with `permission.update` on the core's revision (ADR-0084): only
  // the user changes it, here. The core turns on
  // what a plugin needs with it, and off what needs a plugin
  // turned off (ADR-0095, ADR-0160): the page says the first, and sends
  // `plugin.disable` straight away while the core publishes a notice when
  // dependent plugins were stopped too. The connections of `connection.list` follow the plugins
  // (ADR-0102), each with its state from the store; « Ajouter une
  // connexion » opens the window that adds one, whose « Essayer » leaves for
  // the conversation.
  import { onDestroy, untrack } from "svelte";
  import type { Send } from "../bridge/send";
  import { localized } from "../localized";
  import type { Navigator } from "../nav/navigator.svelte";
  import { FULLSCREEN } from "../nav/screen";
  import type { AccountInfo } from "../protocol/AccountInfo";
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
  import { type Sentence, texts } from "../texts";
  import type { ToolLevel } from "../texts/plugins";
  import Button from "../ui/Button.svelte";
  import AccountCard from "./AccountCard.svelte";
  import ConnectionCard from "./ConnectionCard.svelte";
  import ConnectionDialog from "./ConnectionDialog.svelte";
  import { accountKey, accountRefusal, connectionRefusal, current, isConnected, unlisted } from "./connections";
  import FunctionCard from "./FunctionCard.svelte";
  import FunctionList from "./FunctionList.svelte";
  import Message from "../ui/Message.svelte";
  import { alsoOn, drawnState, isOn, pluginRefusal } from "./functions";
  import { accepted, refusalText } from "./permissions";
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
  /** Whether the first read of `connection.list` ended. */
  let connectionsRead = $state(false);
  /** Connection commands not yet answered, and the last refusal of each. */
  let connectionSending = $state<Record<ConnectionId, boolean>>({});
  let connectionRefusals = $state<Record<ConnectionId, Sentence>>({});
  /** The connection whose removal waits for the user. */
  let removing = $state<ConnectionId | null>(null);
  /** The window that adds a connection is open. */
  let adding = $state(false);
  /** The accounts `account.list` gave. */
  let listedAccounts = $state<AccountInfo[]>([]);
  /** Whether the first read of `account.list` ended. */
  let accountsRead = $state(false);
  /** Account commands not yet answered, and the last refusal of each. */
  let accountSending = $state<Record<string, boolean>>({});
  let accountRefusals = $state<Record<string, Sentence>>({});
  /** Switches moved and not yet answered. */
  let sending = $state<Record<PluginId, boolean>>({});
  let asked = $state<Record<PluginId, Asked>>({});
  let refusals = $state<Record<PluginId, Sentence>>({});
  /** A permission change is on its way to the core. */
  let busy = $state(false);
  let notice = $state<{ text: Sentence; problem: boolean } | null>(null);
  /** The notice in the language shown, for the pages. */
  const said = $derived.by(() => (notice === null ? null : { text: notice.text(), problem: notice.problem }));

  const plugins = $derived(listed.kind === "ready" ? listed.plugins : []);
  const connections = $derived(current(listedConnections, hud.connections));
  const accountRows = $derived(
    listedAccounts.map((info) => ({ info, state: hud.accounts[accountKey(info)] ?? info.state })),
  );
  const onCount = $derived(
    plugins.filter((info) => onOf(info)).length +
      connections.filter((info) => isConnected(info.state)).length +
      accountRows.filter((entry) => entry.state.status === "linked").length,
  );
  const selectedConnection = $derived(connections.find((info) => info.connection.id === chosen) ?? null);
  const selectedAccount = $derived(accountRows.find((entry) => accountKey(entry.info) === chosen) ?? null);
  const selected = $derived(
    selectedConnection !== null || selectedAccount !== null
      ? null
      : (plugins.find((info) => info.manifest.plugin.id === chosen) ?? plugins[0] ?? null),
  );

  function pluginName(pluginId: PluginId): string {
    const info = plugins.find((one) => one.manifest.plugin.id === pluginId);
    const name = info?.manifest.plugin.name;
    return name === undefined ? pluginId : localized(name, hud.settings?.language ?? "fr");
  }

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

  let pluginsGen = 0;
  let connectionsGen = 0;
  let accountsGen = 0;
  let seenReload = untrack(() => hud.reloaded);

  async function load(refresh = false): Promise<void> {
    const gen = ++pluginsGen;
    if (!refresh) listed = { kind: "loading" };
    try {
      const outcome = await send({ type: "plugin.list" });
      if (gen !== pluginsGen) return;
      if (outcome.status === "plugins") listed = { kind: "ready", plugins: outcome.plugins };
      // `unavailable`: no service of this core handles `plugin.list`.
      else if (outcome.status === "rejected" && outcome.error.code === "unavailable") listed = { kind: "missing" };
      // Also on a refresh: the list read before holds states the lost events replaced.
      else listed = { kind: "failed" };
    } catch {
      if (gen === pluginsGen) listed = { kind: "failed" };
    }
  }

  /** Reads the connections; none when the core has no connection service. */
  async function loadConnections(): Promise<void> {
    const gen = ++connectionsGen;
    try {
      const outcome = await send({ type: "connection.list" });
      if (gen !== connectionsGen) return;
      if (outcome.status === "connections") listedConnections = outcome.connections;
    } catch {
      if (gen === connectionsGen && !connectionsRead) listedConnections = [];
    } finally {
      if (gen === connectionsGen) connectionsRead = true;
    }
  }

  /** Reads the plugin accounts; none when the core has no account service. */
  async function loadAccounts(): Promise<void> {
    const gen = ++accountsGen;
    try {
      const outcome = await send({ type: "account.list" });
      if (gen !== accountsGen) return;
      if (outcome.status === "accounts") listedAccounts = outcome.accounts;
    } catch {
      if (gen === accountsGen && !accountsRead) listedAccounts = [];
    } finally {
      if (gen === accountsGen) accountsRead = true;
    }
  }

  // After lost events, the store cleared `plugins`, `connections` and
  // `accounts`: forget accepted switches (whose `seen` was `undefined` before
  // any event) and read the lists again without flashing the loading state.
  $effect(() => {
    const reloaded = hud.reloaded;
    if (reloaded === null || reloaded === seenReload) return;
    seenReload = reloaded;
    untrack(() => {
      asked = {};
      void load(true);
      void loadConnections();
      void loadAccounts();
    });
  });

  onDestroy(() => {
    pluginsGen += 1;
    connectionsGen += 1;
    accountsGen += 1;
  });

  /** Sends a command about one plugin account, and keeps why it was refused. */
  async function onAccount(
    info: AccountInfo,
    command: Extract<Command, { type: "account.link" | "account.unlink" }>,
  ): Promise<void> {
    const key = accountKey(info);
    accountSending[key] = true;
    delete accountRefusals[key];
    let outcome: CommandOutcome | null;
    try {
      outcome = await send(command);
    } catch {
      outcome = null;
    } finally {
      delete accountSending[key];
    }
    if (outcome === null) accountRefusals[key] = () => texts.connections.refused.unreachable;
    else if (outcome.status === "rejected") {
      const { error } = outcome;
      accountRefusals[key] = () => accountRefusal(error);
    }
  }

  // A connection id published with no entry in the list was added while
  // the page is open: read the list again for it.
  $effect(() => {
    if (!connectionsRead) return;
    const published = Object.fromEntries(Object.entries(hud.connections));
    const unknown = untrack(() => unlisted(listedConnections, published));
    if (unknown.length > 0) void loadConnections();
  });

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
    if (outcome === null) connectionRefusals[connectionId] = () => texts.connections.refused.unreachable;
    else if (outcome.status === "rejected") {
      const { error } = outcome;
      connectionRefusals[connectionId] = () => connectionRefusal(error);
    }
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

  async function toggle(pluginId: PluginId, on: boolean): Promise<void> {
    if (sending[pluginId] !== undefined) return;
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
    if (outcome === null) refusals[pluginId] = () => texts.functions.refused.unreachable;
    else if (outcome.status === "rejected") {
      const { error } = outcome;
      refusals[pluginId] = () => pluginRefusal(error);
    }
    else asked[pluginId] = { on, seen: hud.plugins[pluginId] };
  }

  /** Sends the permissions `change` makes, whole, on the core's revision. */
  async function update(change: (current: PermissionSettings) => PermissionSettings): Promise<void> {
    if (busy || permissions.kind !== "ready") return;
    const next = change(permissions.settings);
    busy = true;
    notice = null;
    try {
      let outcome: CommandOutcome;
      try {
        outcome = await send({ type: "permission.update", settings: next });
      } catch {
        notice = { text: () => texts.permissions.refused.unreachable, problem: true };
        return;
      }
      if (outcome.status !== "rejected") {
        permissions = { kind: "ready", settings: accepted(next) };
        notice = { text: () => texts.functions.saved, problem: false };
        return;
      }
      if (outcome.error.code === "conflict" && (await loadPermissions())) {
        notice = { text: () => texts.permissions.refused.conflict, problem: true };
      } else {
        const { error } = outcome;
        notice = { text: () => refusalText(error), problem: true };
      }
    } finally {
      busy = false;
    }
  }

  /** A switch of the list moved: its function's page shows, to say what follows. */
  function switched(info: PluginInfo, on: boolean): void {
    choose(info.manifest.plugin.id);
    void toggle(info.manifest.plugin.id, on);
  }

  function choose(id: PluginId | ConnectionId): void {
    chosen = id;
    removing = null;
    notice = null;
  }

  void load();
  void loadConnections();
  void loadAccounts();
  void loadPermissions();
</script>

<div class="head">
  <p class="lead">{texts.functions.lead}</p>
  {#if listed.kind === "ready" && plugins.length + connections.length + accountRows.length > 0}
    <p class="count">{texts.functions.count(onCount, plugins.length + connections.length + accountRows.length)}</p>
  {/if}
</div>
{#if listed.kind === "loading"}
  <p class="note" role="status">{texts.functions.loading}</p>
{:else if listed.kind === "missing"}
  <p class="note">{texts.functions.missing}</p>
{:else if listed.kind === "failed"}
  <Message tone="error" class="functions-problem" role="alert">{texts.functions.loadFailed}</Message>
  <Button onclick={() => void load()}>{texts.functions.retry}</Button>
{:else if plugins.length === 0 && connections.length === 0 && accountRows.length === 0}
  <p class="note">{texts.functions.none}</p>
  <Button onclick={() => (adding = true)}>{texts.connections.add}</Button>
{:else}
  <div class="manager">
    <FunctionList
      {plugins}
      selected={chosen ?? selected?.manifest.plugin.id ?? null}
      {connections}
      accounts={listedAccounts}
      publishedAccounts={hud.accounts}
      language={hud.settings?.language ?? "fr"}
      {stateOf}
      {onOf}
      switching={(id) => sending[id] !== undefined}
      onchoose={choose}
      onswitch={switched}
      onchooseconnection={choose}
      onchooseaccount={(info) => choose(accountKey(info))}
      onadd={() => (adding = true)}
    />
    {#if selectedAccount !== null}
      {@const key = accountKey(selectedAccount.info)}
      <AccountCard
        info={selectedAccount.info}
        state={selectedAccount.state}
        pluginName={pluginName(selectedAccount.info.pluginId)}
        language={hud.settings?.language ?? "fr"}
        sending={accountSending[key] !== undefined}
        refusal={accountRefusals[key]?.() ?? null}
        onlink={() =>
          void onAccount(selectedAccount.info, {
            type: "account.link",
            pluginId: selectedAccount.info.pluginId,
            accountId: selectedAccount.info.accountId,
          })}
        onunlink={() =>
          void onAccount(selectedAccount.info, {
            type: "account.unlink",
            pluginId: selectedAccount.info.pluginId,
            accountId: selectedAccount.info.accountId,
          })}
      />
    {:else if selectedConnection !== null}
      {@const connectionId = selectedConnection.connection.id}
      <ConnectionCard
        info={selectedConnection}
        sending={connectionSending[connectionId] !== undefined}
        refusal={connectionRefusals[connectionId]?.() ?? null}
        confirmingRemove={removing === connectionId}
        settings={permissions.kind === "ready" ? permissions.settings : null}
        permissionsFailed={permissions.kind === "failed"}
        {busy}
        notice={said}
        onconnect={() => void connect(connectionId)}
        onreconnect={() => void reconnect(connectionId)}
        ondisconnect={() => void disconnect(connectionId)}
        onremove={() => (removing = connectionId)}
        onconfirmremove={() => void remove(connectionId)}
        oncancelremove={() => (removing = null)}
        onlevel={(policy: ToolPolicy, wanted: ToolLevel) => void update((s) => withLevel(s, policy, wanted))}
        onallask={(policies: ToolPolicy[]) => void update((s) => allAsked(s, policies))}
        onretry={() => void loadPermissions()}
      />
    {:else if selected !== null}
      {@const id = selected.manifest.plugin.id}
      <FunctionCard
        info={selected}
        pluginState={stateOf(selected)}
        on={onOf(selected)}
        switching={sending[id] !== undefined}
        refusal={refusals[id]?.() ?? null}
        alsoOn={alsoOn(selected, plugins, onOf, hud.settings?.language ?? "fr")}
        settings={permissions.kind === "ready" ? permissions.settings : null}
        permissionsFailed={permissions.kind === "failed"}
        {busy}
        notice={said}
        language={hud.settings?.language ?? "fr"}
        {send}
        ontoggle={(on) => void toggle(id, on)}
        onlevel={(policy: ToolPolicy, wanted: ToolLevel) => void update((s) => withLevel(s, policy, wanted))}
        onallask={(policies: ToolPolicy[]) => void update((s) => allAsked(s, policies))}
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
    gap: var(--space-48);
    align-items: start;
    margin-top: var(--space-24);
  }

  .note {
    margin: var(--space-16) 0 var(--space-8);
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  :global(.functions-problem) {
    margin: var(--space-16) 0 var(--space-8);
  }
</style>
