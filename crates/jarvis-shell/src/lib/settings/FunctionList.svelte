<script lang="ts">
  // The installed functions, one line each with its switch; then, under
  // « Connexions », the connections to services online and the plugins'
  // accounts, and the button that adds a connection. One line at a time is
  // open, its page under it.
  import type { Snippet } from "svelte";
  import { localized } from "../localized";
  import type { AccountInfo } from "../protocol/AccountInfo";
  import type { AccountState } from "../protocol/AccountState";
  import type { ConnectionInfo } from "../protocol/ConnectionInfo";
  import type { Lang } from "../protocol/Lang";
  import type { PluginId } from "../protocol/PluginId";
  import type { PluginInfo } from "../protocol/PluginInfo";
  import type { PluginState } from "../protocol/PluginState";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import { accountKey, accountLine, connectionLine, connectionTools, isConnected, isOnThisComputer } from "./connections";
  import FunctionRow from "./FunctionRow.svelte";
  import { alsoOn, rowLine } from "./functions";

  let {
    plugins,
    open,
    reveal,
    connections,
    accounts,
    publishedAccounts,
    language,
    count,
    stateOf,
    onOf,
    switching,
    refusalOf,
    ontoggle,
    onswitch,
    onadd,
    pluginPage,
    connectionPage,
    accountPage,
    offline = false,
  }: {
    /** Every plugin installed. */
    plugins: readonly PluginInfo[];
    /** The plugin, connection or account whose line is open. */
    open: string | null;
    /** The line a link names. */
    reveal: string | null;
    /** Every connection recorded, with its last state. */
    connections: readonly ConnectionInfo[];
    /** Every account the plugins declare. */
    accounts: readonly AccountInfo[];
    /** Each account's last state, by `pluginId/accountId`. */
    publishedAccounts: Readonly<Record<string, AccountState | null>>;
    /** The settings' language, for the plugins' names. */
    language: Lang;
    /** How many are on, of all. */
    count: string;
    stateOf: (info: PluginInfo) => PluginState;
    onOf: (info: PluginInfo) => boolean;
    /** A move of the plugin's switch is on its way to the core. */
    switching: (id: PluginId) => boolean;
    refusalOf: (id: PluginId) => string | null;
    /** Opens the line, or closes it. */
    ontoggle: (key: string) => void;
    onswitch: (id: PluginId, on: boolean) => void;
    onadd: () => void;
    pluginPage: Snippet<[PluginInfo]>;
    connectionPage: Snippet<[ConnectionInfo]>;
    accountPage: Snippet<[AccountInfo, AccountState]>;
    /** No internet: a linked service online says it will be read again. */
    offline?: boolean;
  } = $props();
</script>

<ul aria-label={texts.settings.functions}>
  {#each plugins as info (info.manifest.plugin.id)}
    {@const id = info.manifest.plugin.id}
    {@const line = rowLine(info, stateOf(info), alsoOn(info, plugins, onOf, language), language)}
    <FunctionRow
      name={localized(info.manifest.plugin.name, language)}
      line={line.text}
      problem={line.problem}
      on={onOf(info)}
      open={id === open}
      reveal={id === reveal}
      switching={switching(id)}
      refusal={refusalOf(id)}
      onchoose={() => ontoggle(id)}
      onswitch={(on) => onswitch(id, on)}
    >
      {@render pluginPage(info)}
    </FunctionRow>
  {/each}
</ul>
{#if connections.length + accounts.length > 0}
  <h2 class="text-body weight-semibold">{texts.connections.title}</h2>
  <ul aria-label={texts.connections.title}>
    {#each connections as info (info.connection.id)}
      {@const id = info.connection.id}
      {@const line = connectionLine(info.state, info.connection.kind === "local")}
      {@const tools = isConnected(info.state) ? ` · ${texts.functions.tools(connectionTools(info.state).length)}` : ""}
      {@const waits = offline && !isOnThisComputer(info.connection) && isConnected(info.state)}
      <FunctionRow
        name={info.connection.name}
        line={line.problem
          ? `${texts.connections.tag} · ${line.text}`
          : waits
            ? texts.connections.offline
            : `${texts.connections.tag}${tools}`}
        problem={line.problem}
        status={line.problem ? null : { text: line.text, ok: isConnected(info.state) }}
        open={id === open}
        reveal={id === reveal}
        onchoose={() => ontoggle(id)}
      >
        {@render connectionPage(info)}
      </FunctionRow>
    {/each}
    {#each accounts as info (accountKey(info))}
      {@const key = accountKey(info)}
      {@const accountState = publishedAccounts[key] ?? info.state}
      {@const line = accountLine(accountState)}
      <FunctionRow
        name={localized(info.name, language)}
        line={line.problem
          ? `${texts.connections.accountTag} · ${line.text}`
          : offline && accountState.status === "linked"
            ? texts.connections.offline
            : texts.connections.accountTag}
        problem={line.problem}
        status={line.problem ? null : { text: line.text, ok: accountState.status === "linked" }}
        open={key === open}
        onchoose={() => ontoggle(key)}
      >
        {@render accountPage(info, accountState)}
      </FunctionRow>
    {/each}
  </ul>
{/if}
<div class="add">
  <Button onclick={onadd}>{texts.connections.add}</Button>
  <p class="count text-caption">{count}</p>
</div>

<style>
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  h2 {
    margin: var(--space-24) 0 var(--space-8);
  }

  .add {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-8) var(--space-16);
    margin-top: var(--space-12);
  }

  .count {
    margin: 0;
    color: var(--color-text-muted);
  }
</style>
