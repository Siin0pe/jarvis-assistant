<script lang="ts">
  // « Autorisations » (no mockup: drawn like « Écoute et mémoire »,
  // two columns of rows with a button at their end). The settings come from
  // `permission.settings`; every change sends them whole with
  // `permission.update`, on the core's revision, and the core decides: a
  // refusal leaves the screen as the core has it. Nothing here offers what
  // the core refuses: no rule is added by hand, so no « always » on a whole
  // confirmed tool or a system command; rules come from the cards' answers.
  import { tick } from "svelte";
  import type { Send } from "../bridge/send";
  import { loadPlugins } from "../fullscreen/edges/functions";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { PermissionSettings } from "../protocol/PermissionSettings";
  import type { ValidationMode } from "../protocol/ValidationMode";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import Select from "../ui/Select.svelte";
  import { focusAfterRemoval } from "./focus";
  import PermissionFolders from "./PermissionFolders.svelte";
  import {
    VALIDATION_MODES,
    accepted,
    refusalText,
    ruleLine,
    toolNames,
    withForbidden,
    withValidation,
    withoutForbidden,
    withoutRule,
  } from "./permissions";

  let { send }: { send: Send } = $props();

  type Loaded =
    | { kind: "loading" }
    | { kind: "failed" }
    | { kind: "ready"; settings: PermissionSettings; dataFolder: string };

  let loaded = $state<Loaded>({ kind: "loading" });
  /** A change is on its way to the core: the controls wait for its answer. */
  let busy = $state(false);
  /** The last change's outcome, read by a screen reader. */
  let notice: { text: string; problem: boolean } | null = $state(null);
  /** The mode the select shows: the core's, or « off » while the warning asks. */
  let mode = $state<ValidationMode>("sensitive");
  let confirmingOff = $state(false);
  let rulesList: HTMLElement | undefined = $state();

  const settings = $derived(loaded.kind === "ready" ? loaded.settings : null);
  /** The tools' names from `plugin.list`; empty until it answers, or when it cannot. */
  let names = $state<ReadonlyMap<string, string>>(new Map());
  const lines = $derived(settings?.rules.map((rule) => ruleLine(rule, names)) ?? []);
  const modes = VALIDATION_MODES.map((value) => ({ value, label: texts.permissions.validation[value] }));

  /** Reads the core's settings; `false` when they could not be read. */
  async function load(): Promise<boolean> {
    try {
      const outcome = await send({ type: "permission.settings" });
      if (outcome.status !== "permission_settings") throw new Error(outcome.status);
      show(outcome.settings, outcome.dataFolder);
      return true;
    } catch {
      if (loaded.kind !== "ready") loaded = { kind: "failed" };
      return false;
    }
  }

  function show(next: PermissionSettings, dataFolder: string): void {
    loaded = { kind: "ready", settings: next, dataFolder };
    mode = next.validation;
    confirmingOff = false;
  }

  /**
   * Sends `next` whole; `true` once the core accepted it, and the screen
   * shows it. On a conflict the core's newer settings are read again.
   */
  async function update(change: (current: PermissionSettings) => PermissionSettings, done: string): Promise<boolean> {
    if (busy || loaded.kind !== "ready") return false;
    const { dataFolder } = loaded;
    const next = change(loaded.settings);
    busy = true;
    notice = null;
    try {
      let outcome: CommandOutcome;
      try {
        outcome = await send({ type: "permission.update", settings: next });
      } catch {
        return refuse(texts.permissions.refused.unreachable);
      }
      if (outcome.status !== "rejected") {
        show(accepted(next), dataFolder);
        notice = { text: done, problem: false };
        return true;
      }
      // A conflict: the core's settings changed meanwhile. The controls
      // wait for them, and say so only once they are shown.
      if (outcome.error.code === "conflict" && (await load())) {
        notice = { text: texts.permissions.refused.conflict, problem: true };
        return false;
      }
      return refuse(refusalText(outcome.error));
    } finally {
      busy = false;
    }
  }

  /** Leaves the screen as the core has it, and says why nothing changed. */
  function refuse(text: string): false {
    notice = { text, problem: true };
    if (loaded.kind === "ready") mode = loaded.settings.validation;
    confirmingOff = false;
    return false;
  }

  async function removeRule(index: number): Promise<void> {
    const title = lines[index].title;
    if (!(await update((s) => withoutRule(s, index), texts.permissions.removed(title)))) return;
    await tick();
    if (rulesList) focusAfterRemoval(rulesList, "li button", index, "h3");
  }

  /** Reads the select itself: its own `change` may reach this before the binding. */
  function onmode(event: Event): void {
    mode = (event.currentTarget as HTMLSelectElement).value as ValidationMode;
    if (settings === null || mode === settings.validation) {
      confirmingOff = false;
      return;
    }
    confirmingOff = mode === "off";
    const chosen = mode;
    if (!confirmingOff) void update((s) => withValidation(s, chosen), texts.permissions.saved);
  }

  function turnOff(): void {
    void update((s) => withValidation(s, "off"), texts.permissions.saved);
  }

  function forbid(folder: string): Promise<boolean> {
    return update((s) => withForbidden(s, folder), texts.permissions.forbiddenAdded(folder));
  }

  function allow(index: number, folder: string): Promise<boolean> {
    return update((s) => withoutForbidden(s, index), texts.permissions.forbiddenRemoved(folder));
  }

  function keepValidation(): void {
    confirmingOff = false;
    mode = settings?.validation ?? mode;
  }

  /** Reads the tools' names from the plugins; the core's names stay without them. */
  async function loadNames(): Promise<void> {
    const plugins = await loadPlugins(send);
    if (plugins !== null) names = toolNames(plugins);
  }

  void load();
  void loadNames();
</script>

<div class="columns" aria-busy={loaded.kind === "loading" || busy}>
  <section aria-labelledby="rules-title">
    <h2 id="rules-title" class="text-title">{texts.permissions.rulesTitle}</h2>
    <p class="lead">{texts.permissions.rulesLead}</p>

    {#if loaded.kind === "loading"}
      <p class="note" role="status">{texts.permissions.loading}</p>
    {:else if loaded.kind === "failed"}
      <p class="note problem" role="alert">{texts.permissions.loadFailed}</p>
      <Button onclick={() => void load()}>{texts.permissions.retry}</Button>
    {:else}
      <div class="validation">
        <label for="validation-mode">{texts.permissions.validationLabel}</label>
        <Select id="validation-mode" options={modes} bind:value={mode} disabled={busy} onchange={onmode} />
      </div>
      {#if confirmingOff}
        <div class="warning" role="alert">
          <p>{texts.permissions.offWarning}</p>
          <div class="actions">
            <Button variant="danger" aria-disabled={busy} onclick={turnOff}>
              {texts.permissions.offConfirm}
            </Button>
            <Button onclick={keepValidation}>{texts.permissions.offCancel}</Button>
          </div>
        </div>
      {/if}

      <div class="rules" bind:this={rulesList}>
        <h3 class="list-title" tabindex="-1">{texts.permissions.rulesListTitle}</h3>
        {#if lines.length === 0}
          <p class="note">{texts.permissions.rulesEmpty}</p>
        {:else}
          <ul>
            {#each lines as line, index (`${index}:${line.title}:${line.detail}`)}
              <li class="row">
                <span class="text">
                  <span class="title">{line.title}</span>
                  <span class="detail"><span class="effect">{line.effect}</span> · {line.detail}</span>
                </span>
                <Button size="compact" aria-disabled={busy} aria-label={texts.permissions.removeRule(line.title)} onclick={() => void removeRule(index)}>
                  {texts.permissions.remove}
                </Button>
              </li>
            {/each}
          </ul>
        {/if}
      </div>
    {/if}

    <div class="live" role="status">
      {#if notice !== null}
        <p class="note" class:problem={notice.problem}>{notice.text}</p>
      {/if}
    </div>
  </section>

  {#if loaded.kind === "ready"}
    <PermissionFolders
      settings={loaded.settings}
      dataFolder={loaded.dataFolder}
      {busy}
      onforbid={forbid}
      onallow={allow}
    />
  {/if}
</div>

<style>
  /* « Écoute et mémoire »'s two columns. */
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: var(--space-56);
    align-content: start;
  }

  h2,
  h3 {
    margin: 0;
  }

  .lead {
    margin: var(--space-8) 0 var(--space-24);
    font-size: var(--text-lead);
    color: var(--color-text-muted);
  }

  .validation {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    font-size: var(--text-body);
  }

  .warning {
    margin-top: var(--space-16);
    padding: var(--space-14) var(--space-16);
    border: var(--stroke-hairline) solid var(--color-warning);
    border-radius: var(--radius);
    font-size: var(--text-small);
  }

  .warning p {
    margin: 0 0 var(--space-12);
  }

  .actions {
    display: flex;
    gap: var(--space-10);
    flex-wrap: wrap;
  }

  .rules {
    margin-top: var(--space-28);
  }

  .list-title {
    font-size: var(--text-body);
    font-weight: var(--weight-semibold);
    padding-bottom: var(--space-10);
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  /* « Écoute et mémoire »'s memory rows: the text, then « Oublier ». */
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--space-16);
    align-items: center;
    padding: 13px 0;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .row:last-child {
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .title {
    display: block;
    font-size: var(--text-body);
    line-height: 1.4;
    overflow-wrap: anywhere;
  }

  .detail {
    display: block;
    margin-top: 3px;
    font-size: var(--text-caption);
    color: var(--color-text-muted);
    overflow-wrap: anywhere;
  }

  .effect {
    color: var(--color-text-soft);
  }

  .note {
    margin: var(--space-16) 0 0;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .problem {
    color: var(--color-danger);
  }
</style>
