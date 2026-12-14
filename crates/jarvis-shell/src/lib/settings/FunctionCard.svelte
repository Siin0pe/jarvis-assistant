<script lang="ts">
  // One function's page, beside the list: its name, what it does, its
  // version and state, its switch at the top right; its accesses from its
  // manifest's `permissions`, a row of labels with the granted ones filled;
  // then its tools with their permission, and its own settings when its
  // manifest declares some. Off, its tools are dimmed and it names the
  // functions its switch turns on too; a switch-off that would turn off
  // functions needing it waits for the user's answer.
  import type { Send } from "../bridge/send";
  import type { PermissionSettings } from "../protocol/PermissionSettings";
  import type { PluginInfo } from "../protocol/PluginInfo";
  import type { PluginState } from "../protocol/PluginState";
  import type { ToolPolicy } from "../protocol/ToolPolicy";
  import { texts } from "../texts";
  import type { ToolLevel } from "../texts/plugins";
  import Button from "../ui/Button.svelte";
  import Switch from "../ui/Switch.svelte";
  import { accesses, stateLine } from "./functions";
  import PluginSettingsForm from "./PluginSettingsForm.svelte";
  import ToolList from "./ToolList.svelte";

  let {
    info,
    pluginState,
    on,
    switching,
    refusal,
    alsoOn,
    neededBy,
    settings,
    permissionsFailed,
    busy,
    notice,
    send,
    ontoggle,
    onconfirmoff,
    oncanceloff,
    onlevel,
    onallask,
    onremoverule,
    onretry,
  }: {
    info: PluginInfo;
    pluginState: PluginState;
    /** The switch's position, as the core says it. */
    on: boolean;
    /** A move is on its way to the core. */
    switching: boolean;
    /** Why the last move was refused. */
    refusal: string | null;
    /** The plugins it needs that are off, by name. */
    alsoOn: string[];
    /** The plugins on that need it, by name, while its switch-off waits. */
    neededBy: string[] | null;
    /** The permissions, once read. */
    settings: PermissionSettings | null;
    permissionsFailed: boolean;
    /** A permission change is on its way. */
    busy: boolean;
    notice: { text: string; problem: boolean } | null;
    send: Send;
    ontoggle: (on: boolean) => void;
    onconfirmoff: () => void;
    oncanceloff: () => void;
    onlevel: (policy: ToolPolicy, wanted: ToolLevel) => void;
    onallask: (policies: ToolPolicy[]) => void;
    onremoverule: (index: number, value: string) => Promise<boolean>;
    onretry: () => void;
  } = $props();

  const meta = $derived(info.manifest.plugin);
  const tools = $derived(info.manifest.engine?.tools ?? []);
  const line = $derived(stateLine(pluginState));
  const hasSettings = $derived(info.manifest.settings.length > 0);
  let tab = $state<"tools" | "settings">("tools");
  /** The drawn position: the core's; a move is put back at once and only asked for. */
  let shown = $derived(on);
  const id = $props.id();

  /** Arrows move between the two tabs, as a tab list does. */
  function onkey(event: KeyboardEvent): void {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    event.preventDefault();
    tab = tab === "tools" ? "settings" : "tools";
    document.getElementById(`${id}-tab-${tab}`)?.focus();
  }
</script>

<section class="card" class:off={!on} aria-labelledby="{id}-name">
  <div class="head">
    <div class="text">
      <h3 id="{id}-name">{meta.name}</h3>
      <p class="description">{meta.description}</p>
      <p class="meta">{texts.functions.version(meta.version)} · <span class:problem={line.problem}>{line.text}</span></p>
      {#if !on && alsoOn.length > 0}
        <p class="also">{texts.functions.alsoOn(alsoOn)}</p>
      {/if}
    </div>
    <Switch
      bind:checked={shown}
      label={texts.functions.enable(meta.name)}
      disabled={switching}
      onchange={() => {
        const wanted = shown;
        shown = on;
        ontoggle(wanted);
      }}
    />
  </div>
  {#if neededBy !== null}
    <div class="confirm" role="alert">
      <p>{texts.functions.neededBy(neededBy, meta.name)}</p>
      <div class="actions">
        <Button variant="warning" onclick={onconfirmoff}>{texts.functions.offAll(neededBy.length)}</Button>
        <Button onclick={oncanceloff}>{texts.functions.cancel}</Button>
      </div>
    </div>
  {/if}
  <p class="refusal" role="status">{refusal ?? ""}</p>

  <h4>{texts.functions.access.title}</h4>
  <ul class="access">
    {#each accesses(meta) as access (access.right)}
      <li class:granted={access.granted} class:outside={access.outside}>{access.title} · {access.value}</li>
    {/each}
  </ul>

  {#if hasSettings}
    <div class="tabs" role="tablist" aria-label={texts.functions.tabs.label}>
      {#each ["tools", "settings"] as const as entry (entry)}
        <button
          type="button"
          role="tab"
          id="{id}-tab-{entry}"
          aria-selected={tab === entry}
          aria-controls="{id}-pane"
          tabindex={tab === entry ? 0 : -1}
          onclick={() => (tab = entry)}
          onkeydown={onkey}
        >
          {texts.functions.tabs[entry]}
        </button>
      {/each}
    </div>
  {:else}
    <h4 class="dims">{texts.functions.tabs.tools}</h4>
  {/if}

  <div
    class="pane"
    class:dims={tab === "tools" || !hasSettings}
    id="{id}-pane"
    role={hasSettings ? "tabpanel" : undefined}
    aria-labelledby={hasSettings ? `${id}-tab-${tab}` : undefined}
  >
    {#if tab === "settings" && hasSettings}
      {#key meta.id}
        <PluginSettingsForm pluginId={meta.id} decls={info.manifest.settings} {send} />
      {/key}
    {:else}
      <ToolList {tools} {settings} {permissionsFailed} {busy} {notice} {onlevel} {onallask} {onremoverule} {onretry} />
    {/if}
  </div>
</section>

<style>
  .head {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--space-24);
    align-items: start;
    padding-bottom: var(--space-20);
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  h3,
  h4,
  p {
    margin: 0;
  }

  h3 {
    font-size: var(--text-subtitle);
    font-weight: var(--weight-semibold);
    line-height: var(--leading-title);
  }

  .description {
    margin-top: var(--space-6);
    font-size: var(--text-body);
    line-height: var(--leading-body);
    color: var(--color-text-soft);
  }

  .meta {
    margin-top: var(--space-6);
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .also {
    margin-top: var(--space-6);
    font-size: var(--text-small);
    color: var(--color-accent);
  }

  .confirm {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-10) var(--space-16);
    align-items: center;
    justify-content: space-between;
    margin-top: var(--space-16);
    padding: var(--space-12) var(--space-16);
    border: var(--stroke-hairline) solid var(--color-line);
    border-left-color: var(--color-warning);
    border-radius: var(--radius);
    font-size: var(--text-small);
  }

  .confirm .actions {
    display: flex;
    gap: var(--space-8);
  }

  .refusal {
    font-size: var(--text-small);
    color: var(--color-danger);
  }

  .refusal:not(:empty) {
    padding-top: var(--space-10);
  }

  h4 {
    margin: var(--space-28) 0 var(--space-10);
    font-size: var(--text-section);
    font-weight: var(--weight-semibold);
  }

  .access {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8);
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .access li {
    padding: var(--space-4) var(--space-10);
    font-size: var(--text-small);
    color: var(--color-text-muted);
    border: var(--stroke-hairline) solid var(--color-line-faint);
    border-radius: var(--radius);
    overflow-wrap: anywhere;
  }

  .access li.granted {
    color: var(--color-text);
    background: var(--color-accent-fill);
    border-color: var(--color-line);
  }

  .access li.outside {
    color: var(--color-warning);
  }

  .tabs {
    display: flex;
    gap: var(--space-4);
    margin-top: var(--space-20);
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .tabs button {
    min-height: var(--target-min);
    padding: var(--space-10) var(--space-12);
    font: inherit;
    font-size: var(--text-section);
    font-weight: var(--weight-semibold);
    color: var(--color-text-muted);
    background: transparent;
    border: 0;
    border-bottom: 2px solid transparent;
    cursor: pointer;
  }

  .tabs button:hover {
    color: var(--color-text);
  }

  .tabs button[aria-selected="true"] {
    color: var(--color-text);
    border-bottom-color: var(--color-accent);
  }

  .tabs + .pane {
    padding-top: var(--space-12);
  }

  .off .dims {
    opacity: var(--opacity-disabled);
  }

  .problem {
    color: var(--color-danger);
  }
</style>
