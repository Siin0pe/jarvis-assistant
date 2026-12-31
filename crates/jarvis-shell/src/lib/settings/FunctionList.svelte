<script lang="ts">
  // The installed functions, one line each with its tools, its state and
  // its switch; then the connections to services online, which are
  // connected from their page; then the button that adds a connection.
  import type { AccountInfo } from "../protocol/AccountInfo";
  import type { AccountState } from "../protocol/AccountState";
  import type { ConnectionId } from "../protocol/ConnectionId";
  import type { ConnectionInfo } from "../protocol/ConnectionInfo";
  import type { PluginId } from "../protocol/PluginId";
  import type { PluginInfo } from "../protocol/PluginInfo";
  import type { PluginState } from "../protocol/PluginState";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import { accountKey, accountLine, connectionLine, connectionTools, isConnected } from "./connections";
  import FunctionRow from "./FunctionRow.svelte";
  import { stateLine } from "./functions";
  import { localized } from "../localized";
  import type { Lang } from "../protocol/Lang";

  let {
    plugins,
    selected,
    connections,
    accounts,
    publishedAccounts,
    language,
    stateOf,
    onOf,
    switching,
    onchoose,
    onswitch,
    onchooseconnection,
    onchooseaccount,
    onadd,
  }: {
    /** Every plugin installed. */
    plugins: readonly PluginInfo[];
    /** The plugin, connection or account whose page is shown. */
    selected: PluginId | ConnectionId | null;
    /** Every connection recorded, with its last state. */
    connections: readonly ConnectionInfo[];
    /** Every account the plugins declare. */
    accounts: readonly AccountInfo[];
    /** Each account's last state, by `pluginId/accountId`. */
    publishedAccounts: Readonly<Record<string, AccountState | null>>;
    /** The settings' language, for the plugins' names. */
    language: Lang;
    stateOf: (info: PluginInfo) => PluginState;
    onOf: (info: PluginInfo) => boolean;
    /** A move of the plugin's switch is on its way to the core. */
    switching: (id: PluginId) => boolean;
    onchoose: (id: PluginId) => void;
    onswitch: (info: PluginInfo, on: boolean) => void;
    onchooseconnection: (id: ConnectionId) => void;
    onchooseaccount: (info: AccountInfo) => void;
    onadd: () => void;
  } = $props();
</script>

<div class="list">
  <ul aria-label={texts.settings.functions}>
    {#each plugins as info (info.manifest.plugin.id)}
      {@const meta = info.manifest.plugin}
      {@const line = stateLine(stateOf(info))}
      <FunctionRow
        name={localized(meta.name, language)}
        line="{texts.functions.tools(info.manifest.engine?.tools.length ?? 0)} · {line.text}"
        problem={line.problem}
        on={onOf(info)}
        chosen={meta.id === selected}
        switching={switching(meta.id)}
        onchoose={() => onchoose(meta.id)}
        onswitch={(on) => onswitch(info, on)}
      />
    {/each}
    {#each connections as info (info.connection.id)}
      {@const line = connectionLine(info.state, info.connection.kind === "local")}
      {@const tools = isConnected(info.state) ? ` · ${texts.functions.tools(connectionTools(info.state).length)}` : ""}
      <FunctionRow
        name={info.connection.name}
        line="{texts.connections.tag}{tools} · {line.text}"
        problem={line.problem}
        chosen={info.connection.id === selected}
        onchoose={() => onchooseconnection(info.connection.id)}
      />
    {/each}
    {#each accounts as info (accountKey(info))}
      {@const key = accountKey(info)}
      {@const state = publishedAccounts[key] ?? info.state}
      {@const line = accountLine(state)}
      <FunctionRow
        name={localized(info.name, language)}
        line="{texts.connections.accountTag} · {line.text}"
        problem={line.problem}
        chosen={key === selected}
        onchoose={() => onchooseaccount(info)}
      />
    {/each}
  </ul>
  <div class="add">
    <Button onclick={onadd}>{texts.connections.add}</Button>
  </div>
</div>

<style>
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .add {
    margin-top: var(--space-16);
  }
</style>
