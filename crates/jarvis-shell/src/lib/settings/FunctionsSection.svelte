<script lang="ts">
  // « Fonctions »: the installed plugins of `plugin.list` on the left, with
  // their state and a filter, and the chosen one's page on the right: its
  // switch (`plugin.enable`, `plugin.disable`), its accesses, its tools with
  // their permission and its own settings. Everything shown of a plugin
  // comes from its manifest and its state. A tool's permission is a rule of
  // `permission.settings`, sent whole with `permission.update` on the core's
  // revision (ADR-0084): only the user changes it, here (JAR-192). The
  // core turns on what a plugin needs with it, and off what needs a plugin
  // turned off (ADR-0091): the page says the first, and asks first for the
  // second.
  import type { Send } from "../bridge/send";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { PermissionSettings } from "../protocol/PermissionSettings";
  import type { PluginId } from "../protocol/PluginId";
  import type { PluginInfo } from "../protocol/PluginInfo";
  import type { PluginState } from "../protocol/PluginState";
  import type { ToolPolicy } from "../protocol/ToolPolicy";
  import type { HudState } from "../stores/hud";
  import { texts } from "../texts";
  import type { PluginFilter, ToolLevel } from "../texts/plugins";
  import Button from "../ui/Button.svelte";
  import FunctionCard from "./FunctionCard.svelte";
  import FunctionList from "./FunctionList.svelte";
  import { alsoOff, alsoOn, filtered, isOn, pluginRefusal } from "./functions";
  import { accepted, refusalText } from "./permissions";
  import { allAsked, withLevel } from "./tools";

  let { hud, send }: { hud: HudState; send: Send } = $props();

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
  let filter = $state<PluginFilter>("all");
  let chosen = $state<PluginId | null>(null);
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
  const shown = $derived(filtered(plugins, filter, stateOf));
  const selected = $derived(
    plugins.find((info) => info.manifest.plugin.id === chosen) ?? shown[0] ?? plugins[0] ?? null,
  );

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
      // `unavailable`: no service of this core handles `plugin.list`.
      else if (outcome.status === "rejected" && outcome.error.code === "unavailable") listed = { kind: "missing" };
      else listed = { kind: "failed" };
    } catch {
      listed = { kind: "failed" };
    }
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
        notice = { text: texts.permissions.refused.unreachable, problem: true };
        return;
      }
      if (outcome.status !== "rejected") {
        permissions = { kind: "ready", settings: accepted(next) };
        notice = { text: texts.functions.saved, problem: false };
      } else if (outcome.error.code === "conflict" && (await loadPermissions())) {
        notice = { text: texts.permissions.refused.conflict, problem: true };
      } else {
        notice = { text: refusalText(outcome.error), problem: true };
      }
    } finally {
      busy = false;
    }
  }

  function choose(id: PluginId): void {
    chosen = id;
    confirming = null;
    notice = null;
  }

  void load();
  void loadPermissions();
</script>

{#if listed.kind === "loading"}
  <p class="note" role="status">{texts.functions.loading}</p>
{:else if listed.kind === "missing"}
  <p class="note">{texts.functions.missing}</p>
{:else if listed.kind === "failed"}
  <p class="note problem" role="alert">{texts.functions.loadFailed}</p>
  <Button onclick={() => void load()}>{texts.functions.retry}</Button>
{:else if plugins.length === 0}
  <p class="note">{texts.functions.none}</p>
{:else}
  <div class="manager">
    <FunctionList
      {plugins}
      {shown}
      {filter}
      selected={selected?.manifest.plugin.id ?? null}
      {stateOf}
      {onOf}
      onfilter={(next) => (filter = next)}
      onchoose={choose}
    />
    {#if selected !== null}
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
        onretry={() => void loadPermissions()}
      />
    {/if}
  </div>
{/if}

<style>
  /* The mockup's list column, then the chosen plugin's page. */
  .manager {
    display: grid;
    grid-template-columns: minmax(0, 260px) minmax(0, 1fr);
    gap: var(--space-20);
    align-items: start;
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
