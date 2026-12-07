<script lang="ts">
  // « Confidentialité » (JAR-155, no mockup: drawn like « Écoute et
  // mémoire »). What leaves this computer, where the data is, the logs and
  // where to erase, from the spec (§5 principle 5, §6.6) and the core's
  // answers: the model's address from `profile.list`, the data folder from
  // `permission.settings`, each plugin's right from `plugin.list` once the
  // core lists them (JAR-154). It changes nothing: what the spec leaves open
  // (erasing everything at once) waits for the human's answer on JAR-155.
  import type { Send } from "../bridge/send";
  import type { Navigator } from "../nav/navigator.svelte";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import { modelLine, pluginLines, type ModelLine, type PluginLine } from "./privacy";

  let { send, nav }: { send: Send; nav: Navigator } = $props();

  /** `null` until the core answered. */
  let model: ModelLine | null = $state(null);
  let plugins: PluginLine[] | null = $state(null);
  let dataFolder: string | null = $state(null);

  /** An answer, or a refusal when the core could not be reached. */
  async function ask(command: Parameters<Send>[0]): Promise<CommandOutcome> {
    try {
      return await send(command);
    } catch {
      return { status: "rejected", error: { code: "unavailable", command: command.type } };
    }
  }

  async function load(): Promise<void> {
    const [profiles, listed, permissions] = await Promise.all([
      ask({ type: "profile.list" }),
      ask({ type: "plugin.list" }),
      ask({ type: "permission.settings" }),
    ]);
    model = modelLine(profiles);
    plugins = pluginLines(listed);
    dataFolder = permissions.status === "permission_settings" ? permissions.dataFolder : null;
  }

  void load();
</script>

<div class="columns" aria-busy={model === null}>
  <div class="column">
    <section aria-labelledby="out-title">
      <h2 id="out-title" class="text-title">{texts.privacy.outTitle}</h2>
      <p class="lead">{model?.remote ? texts.privacy.outLeadRemote : texts.privacy.outLead}</p>
      {#if model !== null}
        <ul>
          <li class="row"><span class:network={model.remote}>{model.text}</span></li>
          <li class="row"><span>{texts.privacy.voice}</span></li>
          {#if plugins === null}
            <li class="row"><span class="muted">{texts.privacy.pluginsMissing}</span></li>
          {:else}
            {#each plugins as plugin (plugin.id)}
              <li class="row pair">
                <span>{plugin.name}</span>
                <span class:network={plugin.network} class="muted">{plugin.text}</span>
              </li>
            {/each}
          {/if}
        </ul>
      {/if}
    </section>

    <section aria-labelledby="erase-title">
      <h2 id="erase-title" class="text-title">{texts.privacy.eraseTitle}</h2>
      <p class="lead">{texts.privacy.eraseLead}</p>
      <ul>
        <li class="row pair">
          <span>
            <span class="name">{texts.privacy.memories}</span>
            <span class="muted small">{texts.privacy.memoriesHelp}</span>
          </span>
          <Button size="compact" onclick={() => nav.open({ name: "settings", section: "listening" })}>{texts.privacy.memoriesOpen}</Button>
        </li>
        <li class="row pair">
          <span>
            <span class="name">{texts.privacy.conversations}</span>
            <span class="muted small">{texts.privacy.conversationsHelp}</span>
          </span>
          <Button size="compact" onclick={() => nav.open({ name: "history" })}>{texts.privacy.conversationsOpen}</Button>
        </li>
      </ul>
    </section>
  </div>

  <div class="column">
    <section aria-labelledby="where-title">
      <h2 id="where-title" class="text-title">{texts.privacy.whereTitle}</h2>
      {#if model !== null}
        {#if dataFolder === null}
          <p class="lead problem">{texts.privacy.whereUnknown}</p>
        {:else}
          <p class="lead">{texts.privacy.whereLead}</p>
          <p class="folder">{dataFolder}</p>
        {/if}
      {/if}
      <ul>
        {#each texts.privacy.files as [file, what] (file)}
          <li class="row pair"><span class="file">{file}</span><span class="muted">{what}</span></li>
        {/each}
      </ul>
      <p class="note">{texts.privacy.secrets}</p>
    </section>

    <section aria-labelledby="logs-title">
      <h2 id="logs-title" class="text-title">{texts.privacy.logsTitle}</h2>
      <ul class="after-title">
        <li class="row"><span>{texts.privacy.logsRotation}</span></li>
        <li class="row"><span>{texts.privacy.logsContent}</span></li>
      </ul>
    </section>
  </div>
</div>

<style>
  /* « Écoute et mémoire »'s two columns. */
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: var(--space-56);
    align-content: start;
  }

  .column {
    display: flex;
    flex-direction: column;
    gap: var(--space-32);
  }

  h2 {
    margin: 0;
  }

  .lead {
    margin: var(--space-8) 0 var(--space-18);
    font-size: var(--text-lead);
    color: var(--color-text-muted);
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .after-title {
    margin-top: var(--space-14);
  }

  .row {
    padding: var(--space-10) 0;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
    font-size: var(--text-small);
    line-height: 1.4;
  }

  .row:last-child {
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .pair {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--space-16);
    align-items: center;
  }

  .name {
    display: block;
    font-size: var(--text-body);
  }

  .muted {
    color: var(--color-text-muted);
  }

  .small {
    display: block;
    margin-top: 3px;
    font-size: var(--text-caption);
  }

  .network {
    color: var(--color-warning);
  }

  .folder,
  .file {
    font-family: var(--font-condensed);
    letter-spacing: 0.02em;
    overflow-wrap: anywhere;
  }

  .folder {
    margin: 0 0 var(--space-12);
    font-size: var(--text-small);
  }

  .note {
    margin: var(--space-14) 0 0;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .problem {
    color: var(--color-danger);
  }
</style>
