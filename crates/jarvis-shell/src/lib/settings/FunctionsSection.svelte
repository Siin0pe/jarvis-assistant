<script lang="ts">
  // « Fonctions » (JAR-154, mockup `Plugins`): one switch per built-in plugin
  // of `plugin.list`, sending `plugin.enable` or `plugin.disable`, then the
  // light theme's switch (`theme.select`), the start with the computer
  // (JAR-189) and « Relancer l'accueil » (JAR-269). Everything shown of a
  // plugin comes from its manifest and its state; before the plugin host
  // (JAR-7) the core lists none, and the section says so. The theme sits
  // here as in the mockup: no other section is about how Jarvis looks.
  import type { Send } from "../bridge/send";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { PluginId } from "../protocol/PluginId";
  import type { PluginInfo } from "../protocol/PluginInfo";
  import type { PluginState } from "../protocol/PluginState";
  import type { HudState } from "../stores/hud";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import AutostartRow from "./AutostartRow.svelte";
  import FunctionRow from "./FunctionRow.svelte";
  import { isOn, pluginRefusal, pluginRow, stateLine } from "./functions";
  import Missing from "./Missing.svelte";
  import RestartJourneyRow from "./RestartJourneyRow.svelte";
  import type { ThemeChoice } from "./theme.svelte";

  let { hud, send, theme }: { hud: HudState; send: Send; theme: ThemeChoice } = $props();

  type Listed =
    | { kind: "loading" }
    | { kind: "missing" }
    | { kind: "failed" }
    | { kind: "ready"; plugins: PluginInfo[] };

  /** A switch the core accepted, until its next `plugin.state` replaces `seen`. */
  interface Asked {
    on: boolean;
    seen: PluginState | undefined;
  }

  let listed = $state<Listed>({ kind: "loading" });
  /** Switches moved and not yet answered. */
  let sending = $state<Record<PluginId, boolean>>({});
  let asked = $state<Record<PluginId, Asked>>({});
  let refusals = $state<Record<PluginId, string>>({});

  const rows = $derived(listed.kind === "ready" ? listed.plugins.map((info) => ({ ...pluginRow(info), info })) : []);

  /** The plugin's state: the last `plugin.state`, or the list's. */
  function stateOf(info: PluginInfo): PluginState {
    return hud.plugins[info.manifest.plugin.id] ?? info.state;
  }

  /** The switch's position: the move under way, then the accepted one, then the state. */
  function onOf(info: PluginInfo): boolean {
    const id = info.manifest.plugin.id;
    const answer = asked[id];
    return sending[id] ?? (answer !== undefined && answer.seen === hud.plugins[id] ? answer.on : isOn(stateOf(info)));
  }

  async function load(): Promise<void> {
    listed = { kind: "loading" };
    try {
      const outcome = await send({ type: "plugin.list" });
      if (outcome.status === "plugins") listed = { kind: "ready", plugins: outcome.plugins };
      // No service handles `plugin.list` before the plugin host (JAR-7).
      else if (outcome.status === "rejected" && outcome.error.code === "unavailable") listed = { kind: "missing" };
      else listed = { kind: "failed" };
    } catch {
      listed = { kind: "failed" };
    }
  }

  async function toggle(pluginId: PluginId, on: boolean): Promise<void> {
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

  void load();
</script>

<p class="lead">{texts.functions.lead}</p>

{#if listed.kind === "loading"}
  <p class="note" role="status">{texts.functions.loading}</p>
{:else if listed.kind === "missing"}
  <Missing text={texts.functions.missing} />
{:else if listed.kind === "failed"}
  <p class="note problem" role="alert">{texts.functions.loadFailed}</p>
  <Button onclick={() => void load()}>{texts.functions.retry}</Button>
{:else if rows.length === 0}
  <p class="note">{texts.functions.none}</p>
{/if}

<div class="rows">
  {#each rows as row (row.id)}
    {@const state = stateLine(stateOf(row.info))}
    <FunctionRow
      title={row.title}
      description={row.description}
      note={row.reach.text}
      outside={row.reach.outside}
      status={refusals[row.id] ?? state?.text ?? null}
      problem={refusals[row.id] !== undefined || (state?.problem ?? false)}
      checked={onOf(row.info)}
      disabled={sending[row.id] !== undefined}
      onchange={(on) => void toggle(row.id, on)}
    />
  {/each}
  <FunctionRow
    title={texts.theme.title}
    description={texts.theme.help}
    status={theme.problem}
    problem={theme.problem !== null}
    checked={theme.appearance === "light"}
    disabled={theme.current === null || theme.busy}
    onchange={(on) => void theme.select(on ? "light" : "dark")}
  />
  <AutostartRow {send} />
  <RestartJourneyRow {send} />
</div>

<style>
  .lead {
    max-width: 560px;
    margin: var(--space-8) 0 var(--space-20);
    font-size: var(--text-lead);
    color: var(--color-text-muted);
  }

  .rows {
    display: flex;
    flex-direction: column;
    margin-top: var(--space-20);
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
