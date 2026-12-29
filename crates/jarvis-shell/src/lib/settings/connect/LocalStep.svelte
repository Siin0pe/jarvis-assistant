<script lang="ts">
  // A server installed on the computer (ADR-0181): its program, one argument
  // per line, and its variables apart, where keys belong. The shell confirms
  // the exact command in its own dialog before anything is recorded.
  import { tick } from "svelte";
  import type { ConnectionId } from "../../protocol/ConnectionId";
  import { texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import TextField from "../../ui/TextField.svelte";
  import { failureText, NAME_MAX, refusalOf } from "../connections";
  import Actions from "./Actions.svelte";
  import AlertBox from "./AlertBox.svelte";
  import { isFilled, type LocalDraft, type LocalProblem } from "./local";
  import Spinner from "./Spinner.svelte";

  let {
    draft = $bindable(),
    working,
    problem,
    reducedMotion,
    onadd,
    onshow,
    onback,
  }: {
    draft: LocalDraft;
    /** The confirmation and the recording are under way. */
    working: boolean;
    problem: LocalProblem | null;
    reducedMotion: boolean | null | undefined;
    onadd: () => void;
    onshow: (connectionId: ConnectionId) => void;
    onback: () => void;
  } = $props();

  const local = texts.connections.local;
  const id = $props.id();
  const blocked = $derived(working || !isFilled(draft));
  let rows: HTMLElement | undefined = $state();

  const why = $derived.by(() => {
    if (problem === null) return null;
    if (problem.kind === "exists") return local.exists;
    if (problem.kind !== "refused") return local.problems[problem.kind];
    const { outcome } = problem;
    if (outcome === null) return local.unreadable;
    if (outcome.status === "rejected" && outcome.error.code === "connection_failed")
      return failureText(outcome.error.failure, true);
    return refusalOf(outcome);
  });

  function add(): void {
    if (!blocked) onadd();
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key !== "Enter" || event.isComposing) return;
    event.preventDefault();
    add();
  }

  async function addVariable(): Promise<void> {
    draft.env.push({ name: "", value: "" });
    await tick();
    rows?.querySelector<HTMLInputElement>(".variable:last-child input")?.focus();
  }

  // The button just pressed leaves with its row: the focus moves on first.
  let more: HTMLButtonElement | undefined = $state();

  function removeVariable(index: number): void {
    more?.focus();
    draft.env.splice(index, 1);
  }
</script>

<TextField label={texts.connections.dialog.name} showLabel maxlength={NAME_MAX} bind:value={draft.name} {onkeydown} />
<TextField
  label={local.program}
  showLabel
  autocomplete="off"
  spellcheck={false}
  aria-describedby="{id}-program-help"
  bind:value={draft.command}
  {onkeydown}
/>
<p id="{id}-program-help" class="hint">{local.programHelp}</p>
<div class="arguments">
  <label for="{id}-args">{local.args}</label>
  <textarea
    id="{id}-args"
    rows="3"
    autocomplete="off"
    spellcheck="false"
    aria-describedby="{id}-args-help"
    bind:value={draft.args}
  ></textarea>
</div>
<p id="{id}-args-help" class="hint">{local.argsHelp}</p>
<fieldset bind:this={rows}>
  <legend>{local.variables}</legend>
  {#each draft.env as variable, index (variable)}
    <div class="variable">
      <TextField
        label={local.variableName(index + 1)}
        showLabel
        autocomplete="off"
        spellcheck={false}
        bind:value={variable.name}
        {onkeydown}
      />
      <TextField
        type="password"
        label={local.variableValue(index + 1)}
        showLabel
        autocomplete="off"
        bind:value={variable.value}
        {onkeydown}
      />
      <Button size="compact" aria-label={local.removeVariable(index + 1)} onclick={() => removeVariable(index)}>
        {texts.connections.remove}
      </Button>
    </div>
  {/each}
  <p class="hint">{local.variablesHelp}</p>
  <Button size="compact" bind:ref={more} onclick={() => void addVariable()}>{local.addVariable}</Button>
</fieldset>
{#if why !== null}
  <AlertBox title={why} />
{/if}
{#if working}
  <Spinner text={local.confirming} {reducedMotion} />
{/if}
<Actions>
  {#if problem?.kind === "exists"}
    {@const connectionId = problem.connectionId}
    <Button variant="primary" onclick={() => onshow(connectionId)}>{texts.connections.dialog.seePage}</Button>
  {/if}
  <Button variant={problem?.kind === "exists" ? "secondary" : "primary"} aria-disabled={blocked} onclick={add}>
    {working ? texts.connections.dialog.adding : local.add}
  </Button>
  <Button aria-disabled={working} onclick={() => !working && onback()}>{texts.connections.dialog.back}</Button>
</Actions>

<style>
  .hint {
    margin: calc(-1 * var(--space-8)) 0 0;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .arguments {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  label,
  legend {
    font-size: var(--text-small);
    color: var(--color-text-soft);
  }

  textarea {
    box-sizing: border-box;
    padding: var(--space-8) var(--space-16);
    border: var(--stroke-hairline) solid var(--color-line-faint);
    border-radius: var(--radius);
    background: var(--color-surface-raised);
    color: var(--color-text);
    font: var(--weight-regular) var(--text-body) / var(--leading-body) var(--font-sans);
    resize: vertical;
  }

  textarea:hover {
    border-color: var(--color-line-strong);
  }

  fieldset {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-8);
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }

  legend {
    margin-bottom: var(--space-4);
    padding: 0;
  }

  .variable {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) auto;
    align-items: end;
    align-self: stretch;
    gap: var(--space-8);
  }

  fieldset .hint {
    margin: 0;
  }
</style>
