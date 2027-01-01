<script lang="ts">
  // What a function's line opens: its own settings when its manifest declares
  // some, its tools with their permission, its accesses from its manifest's
  // `permissions`, a row of labels with the granted ones filled, then what it
  // does, its version and its state. Off, its tools are dimmed.
  import type { Send } from "../bridge/send";
  import type { Lang } from "../protocol/Lang";
  import type { PermissionSettings } from "../protocol/PermissionSettings";
  import type { PluginInfo } from "../protocol/PluginInfo";
  import type { PluginState } from "../protocol/PluginState";
  import type { ToolPolicy } from "../protocol/ToolPolicy";
  import { texts } from "../texts";
  import type { ToolLevel } from "../texts/plugins";
  import { accesses, stateLine } from "./functions";
  import { localized } from "../localized";
  import PluginSettingsForm from "./PluginSettingsForm.svelte";
  import ToolList from "./ToolList.svelte";
  import Message from "../ui/Message.svelte";

  let {
    info,
    pluginState,
    on,
    settings,
    permissionsFailed,
    busy,
    notice,
    language,
    send,
    onlevel,
    onallask,
    onretry,
  }: {
    info: PluginInfo;
    pluginState: PluginState;
    /** The switch's position, as the core says it. */
    on: boolean;
    /** The permissions, once read. */
    settings: PermissionSettings | null;
    permissionsFailed: boolean;
    /** A permission change is on its way. */
    busy: boolean;
    notice: { text: string; problem: boolean } | null;
    /** The settings' language, for the plugin's own texts. */
    language: Lang;
    send: Send;
    onlevel: (policy: ToolPolicy, wanted: ToolLevel) => void;
    onallask: (policies: ToolPolicy[]) => void;
    onretry: () => void;
  } = $props();

  const meta = $derived(info.manifest.plugin);
  const tools = $derived(info.manifest.engine?.tools ?? []);
  const line = $derived(stateLine(pluginState));
  const hasSettings = $derived(info.manifest.settings.length > 0);
</script>

<section class="card" class:off={!on} aria-label={localized(meta.name, language)}>
  {#if hasSettings}
    <PluginSettingsForm pluginId={meta.id} decls={info.manifest.settings} {language} {send} />
  {/if}
  {#if tools.length > 0 || !hasSettings}
    <div class="dims">
      <ToolList {tools} {settings} {permissionsFailed} {busy} {notice} {onlevel} {onallask} {onretry} />
    </div>
  {/if}

  <h3 class="text-body weight-semibold">{texts.functions.access.title}</h3>
  <ul class="access">
    {#each accesses(meta) as access (access.right)}
      <li class="text-caption" class:granted={access.granted} class:outside={access.outside}>{access.title} · {access.value}</li>
    {/each}
  </ul>

  {#if tools.length > 0}
    <p class="description text-body">{localized(meta.description, language)}</p>
  {/if}
  <p class="meta text-caption">{texts.functions.version(meta.version)} · <Message as="span" tone={line.problem ? "error" : "neutral"}>{line.text}</Message></p>
</section>

<style>
  h3,
  p {
    margin: 0;
  }

  h3 {
    margin: var(--space-16) 0 var(--space-8);
  }

  .description {
    margin-top: var(--space-12);
    color: var(--color-text-soft);
  }

  .meta {
    margin-top: var(--space-4);
    color: var(--color-text-muted);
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
    padding: var(--space-4) var(--space-8);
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

  .off .dims {
    opacity: var(--opacity-disabled);
  }
</style>
