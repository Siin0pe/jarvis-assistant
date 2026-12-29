<script lang="ts">
  // A plugin's own settings (mockup `Plugins`, « Réglages »): one field per
  // `[[settings]]` of its manifest, read with `plugin.settings`, sent with
  // `plugin.configure`. A secret's field starts empty.
  import type { Send } from "../bridge/send";
  import type { Lang } from "../protocol/Lang";
  import type { PluginId } from "../protocol/PluginId";
  import type { SettingDecl } from "../protocol/SettingDecl";
  import { type Sentence, texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import Select from "../ui/Select.svelte";
  import Switch from "../ui/Switch.svelte";
  import { type Draft, draftOf, settingsRefusal, valuesOf } from "./plugin-settings";

  let {
    pluginId,
    decls,
    language,
    send,
  }: { pluginId: PluginId; decls: SettingDecl[]; language: Lang; send: Send } = $props();

  type Loaded = { kind: "loading" } | { kind: "failed"; text: Sentence } | { kind: "ready"; secretsSet: string[] };

  let loaded = $state<Loaded>({ kind: "loading" });
  let draft = $state<Draft>({});
  let busy = $state(false);
  let notice: { text: Sentence; problem: boolean } | null = $state(null);
  const id = $props.id();

  async function load(): Promise<void> {
    loaded = { kind: "loading" };
    try {
      const outcome = await send({ type: "plugin.settings", pluginId });
      if (outcome.status === "plugin_settings") {
        draft = draftOf(decls, outcome.values);
        loaded = { kind: "ready", secretsSet: outcome.secretsSet };
      } else if (outcome.status === "rejected") {
        const { error } = outcome;
        loaded = { kind: "failed", text: () => settingsRefusal(error) };
      } else {
        loaded = { kind: "failed", text: () => texts.functions.settings.loadFailed };
      }
    } catch {
      loaded = { kind: "failed", text: () => texts.functions.settings.loadFailed };
    }
  }

  async function save(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (busy || loaded.kind !== "ready") return;
    const checked = valuesOf(decls, draft, loaded.secretsSet);
    if ("problem" in checked) {
      const { problem } = checked;
      notice = { text: () => problem(language), problem: true };
      return;
    }
    busy = true;
    notice = null;
    try {
      const outcome = await send({ type: "plugin.configure", pluginId, values: checked.values });
      if (outcome.status === "rejected") {
        const { error } = outcome;
        notice = { text: () => settingsRefusal(error), problem: true };
      } else {
        notice = { text: () => texts.functions.settings.saved, problem: false };
        await load();
      }
    } catch {
      notice = { text: () => texts.functions.settings.refused.unreachable, problem: true };
    } finally {
      busy = false;
    }
  }

  void load();
</script>

{#if loaded.kind === "loading"}
  <p class="note" role="status">{texts.functions.settings.loading}</p>
{:else if loaded.kind === "failed"}
  <p class="note problem" role="alert">{loaded.text()}</p>
  <Button onclick={() => void load()}>{texts.functions.retry}</Button>
{:else}
  {@const secretsSet = loaded.secretsSet}
  <form onsubmit={(event) => void save(event)}>
    {#each decls as decl (decl.key)}
      <div class="field">
        <label for="{id}-{decl.key}">{decl.label[language] ?? decl.label.en}</label>
        {#if decl.kind === "bool"}
          <Switch
            id="{id}-{decl.key}"
            checked={draft[decl.key] === true}
            onchange={(event) => (draft[decl.key] = (event.currentTarget as HTMLInputElement).checked)}
          />
        {:else if decl.kind === "choice"}
          <Select
            id="{id}-{decl.key}"
            options={decl.options.map((value) => ({ value, label: value }))}
            value={String(draft[decl.key] ?? "")}
            onchange={(event) => (draft[decl.key] = (event.currentTarget as HTMLSelectElement).value)}
          />
        {:else}
          <input
            id="{id}-{decl.key}"
            class="input"
            type={decl.kind === "secret" ? "password" : "text"}
            inputmode={decl.kind === "number" ? "decimal" : undefined}
            autocomplete="off"
            required={decl.required && !(decl.kind === "secret" && secretsSet.includes(decl.key))}
            placeholder={decl.kind === "secret" && secretsSet.includes(decl.key) ? texts.functions.settings.secretSet : undefined}
            value={String(draft[decl.key] ?? "")}
            oninput={(event) => (draft[decl.key] = event.currentTarget.value)}
          />
        {/if}
      </div>
    {/each}
    <div class="actions">
      <Button type="submit" variant="primary" aria-disabled={busy}>
        {busy ? texts.functions.settings.saving : texts.functions.settings.save}
      </Button>
    </div>
  </form>
{/if}
<div role="status">
  {#if notice !== null}
    <p class="note" class:problem={notice.problem}>{notice.text()}</p>
  {/if}
</div>

<style>
  form {
    display: flex;
    flex-direction: column;
  }

  .field {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.2fr);
    gap: var(--space-12);
    align-items: center;
    padding: var(--space-12) 0;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .field:first-child {
    border-top: 0;
  }

  label {
    font-size: var(--text-body);
  }

  .input {
    width: 100%;
    min-height: var(--field-min);
    padding: var(--space-8);
    font: inherit;
    font-size: var(--text-body);
    color: var(--color-text);
    background: var(--color-surface);
    border: var(--stroke-hairline) solid var(--color-line);
    border-radius: var(--radius);
  }

  .input:focus-visible {
    outline: var(--focus-ring);
    outline-offset: var(--focus-offset);
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    margin-top: var(--space-12);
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
