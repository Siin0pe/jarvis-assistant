<script lang="ts">
  // « Confidentialité »: the web search's switch, the screens that erase
  // memories and conversations, and Jarvis's folders opened in the system's
  // file manager (`folder.open`).
  import type { Send } from "../bridge/send";
  import type { Navigator } from "../nav/navigator.svelte";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { JarvisFolder } from "../protocol/JarvisFolder";
  import type { PluginInfo } from "../protocol/PluginInfo";
  import type { PluginState } from "../protocol/PluginState";
  import type { HudState } from "../stores/hud";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import FunctionRow from "./FunctionRow.svelte";
  import { isOn, pluginRefusal } from "./functions";
  import { WEB_SEARCH, webSearch } from "./privacy";

  let { hud, send, nav }: { hud: HudState; send: Send; nav: Navigator } = $props();

  const id = $props.id();

  /** `null` while the core has not listed it, or lists it not. */
  let web: PluginInfo | null = $state(null);
  /** The switch moved and not yet answered. */
  let sending: boolean | null = $state(null);
  /** A switch the core accepted, until its next `plugin.state` replaces `seen`. */
  let asked: { on: boolean; seen: PluginState | undefined } | null = $state(null);
  let refusal: string | null = $state(null);
  let folderFailed = $state(false);

  /** The switch's position: the move under way, then the accepted one, then the state. */
  const webOn = $derived.by(() => {
    if (sending !== null) return sending;
    if (asked !== null && asked.seen === hud.plugins[WEB_SEARCH]) return asked.on;
    return web !== null && isOn(hud.plugins[WEB_SEARCH] ?? web.state);
  });

  /** An answer, or `null` when the core could not be reached. */
  async function ask(command: Parameters<Send>[0]): Promise<CommandOutcome | null> {
    try {
      return await send(command);
    } catch {
      return null;
    }
  }

  async function load(): Promise<void> {
    const listed = await ask({ type: "plugin.list" });
    web = listed === null ? null : webSearch(listed);
  }

  async function toggle(on: boolean): Promise<void> {
    sending = on;
    refusal = null;
    const outcome = await ask({ type: on ? "plugin.enable" : "plugin.disable", pluginId: WEB_SEARCH });
    sending = null;
    if (outcome === null) refusal = texts.functions.refused.unreachable;
    else if (outcome.status === "rejected") refusal = pluginRefusal(outcome.error);
    else asked = { on, seen: hud.plugins[WEB_SEARCH] };
  }

  async function open(folder: JarvisFolder): Promise<void> {
    folderFailed = false;
    const outcome = await ask({ type: "folder.open", folder });
    folderFailed = outcome?.status !== "accepted";
  }

  void load();
</script>

<div class="page">
  {#if web !== null}
    <FunctionRow
      title={texts.privacy.webSearch}
      status={refusal}
      problem={refusal !== null}
      checked={webOn}
      disabled={sending !== null}
      onchange={(on) => void toggle(on)}
    />
  {/if}

  <section aria-labelledby="{id}-erase">
    <h2 id="{id}-erase" class="text-title">{texts.privacy.eraseTitle}</h2>
    <ul>
      <li class="row">
        <span id="{id}-memories">{texts.privacy.memories}</span>
        <Button size="compact" aria-describedby="{id}-memories" onclick={() => nav.open({ name: "settings", section: "listening" })}>
          {texts.privacy.open}
        </Button>
      </li>
      <li class="row">
        <span id="{id}-conversations">{texts.privacy.conversations}</span>
        <Button size="compact" aria-describedby="{id}-conversations" onclick={() => nav.open({ name: "history" })}>
          {texts.privacy.open}
        </Button>
      </li>
    </ul>
  </section>

  <section aria-labelledby="{id}-folders">
    <h2 id="{id}-folders" class="text-title">{texts.privacy.foldersTitle}</h2>
    <ul>
      <li class="row">
        <span id="{id}-data">{texts.privacy.dataFolder}</span>
        <Button size="compact" aria-describedby="{id}-data" onclick={() => void open("data")}>{texts.privacy.open}</Button>
      </li>
      <li class="row">
        <span id="{id}-logs">{texts.privacy.logs}</span>
        <Button size="compact" aria-describedby="{id}-logs" onclick={() => void open("logs")}>{texts.privacy.open}</Button>
      </li>
    </ul>
    {#if folderFailed}
      <p class="problem" role="alert">{texts.privacy.openFailed}</p>
    {/if}
  </section>
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--space-32);
    max-width: 560px;
  }

  h2 {
    margin: 0;
  }

  ul {
    list-style: none;
    margin: var(--space-14) 0 0;
    padding: 0;
  }

  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--space-16);
    align-items: center;
    padding: var(--space-10) 0;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
    font-size: var(--text-body);
  }

  .row:last-child {
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .problem {
    margin: var(--space-14) 0 0;
    font-size: var(--text-small);
    color: var(--color-danger);
  }
</style>
