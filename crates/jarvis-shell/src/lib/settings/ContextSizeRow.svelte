<script lang="ts">
  // « Contexte » (`CoreSettings::contextSize`): Automatic, 32k, 128k or
  // 256k, the size the running model was launched with (`used`, from the
  // telemetry) and, for a model the user brought, that it keeps 32k. The
  // choice is sent and followed as « Lecture de l'écran » is.
  import type { Send } from "../bridge/send";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { CoreSettings } from "../protocol/CoreSettings";
  import type { ContextSize } from "../protocol/ContextSize";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import RadioCard from "../ui/RadioCard.svelte";
  import { newest } from "./revision";

  let {
    settings,
    send,
    used,
    brought,
  }: { settings: CoreSettings | null; send: Send; used: number | null; brought: boolean } = $props();

  const SIZES: readonly ContextSize[] = ["automatic", "32k", "128k", "256k"];

  let read: CoreSettings | null = $state(null);
  /** The size sent and accepted, shown until the core reports a newer revision. */
  let asked: { size: ContextSize; revision: number } | null = $state(null);
  let busy = $state(false);
  let problem: string | null = $state(null);

  const core = $derived(newest(read, settings));
  const current = $derived.by(() => {
    if (core === null) return null;
    return asked !== null && core.revision <= asked.revision ? asked.size : core.contextSize;
  });
  let chosen = $derived(current ?? undefined);
  /** The last change of the cards came from an arrow key: it only moves the choice. */
  let arrowed = false;

  async function load(): Promise<void> {
    try {
      const outcome = await send({ type: "settings.get" });
      if (outcome.status === "settings") read = outcome.settings;
    } catch {
      // The choice stays hidden until a reading comes.
    }
  }

  async function choose(size: ContextSize): Promise<void> {
    const base = core;
    if (base === null || busy || size === current) return;
    busy = true;
    problem = null;
    let outcome: CommandOutcome;
    try {
      outcome = await send({ type: "settings.update", settings: { ...base, contextSize: size } });
    } catch {
      outcome = { status: "rejected", error: { code: "unavailable", command: "settings.update" } };
      problem = texts.contextSize.unreachable;
    }
    busy = false;
    if (outcome.status === "accepted") {
      asked = { size, revision: base.revision };
      void load();
      return;
    }
    if (outcome.status === "rejected" && outcome.error.code === "conflict") {
      problem = texts.contextSize.conflict;
      void load();
    } else {
      problem ??= texts.contextSize.other;
    }
    chosen = current ?? undefined;
  }

  function onkeydown(event: KeyboardEvent): void {
    // While a change is sent the card refuses the arrow, so no `change` follows.
    if (event.key.startsWith("Arrow")) arrowed = !busy;
    else if (event.key === "Enter" && chosen !== undefined && chosen !== current) {
      event.preventDefault();
      void choose(chosen as ContextSize);
    }
  }

  function onchange(size: ContextSize): void {
    if (arrowed) {
      arrowed = false;
      return;
    }
    void choose(size);
  }

  void load();
</script>

{#if core !== null}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <fieldset class="context-size" {onkeydown}>
    <legend class="text-label">{texts.contextSize.title}</legend>
    <p class="note">{texts.contextSize.intro}</p>
    {#if used !== null}
      <p class="note">{texts.contextSize.used(used)}</p>
    {/if}
    {#if brought}
      <p class="note">{texts.contextSize.brought}</p>
    {/if}
    {#each SIZES as size (size)}
      <RadioCard
        name="context-size"
        value={size}
        bind:group={chosen}
        title={texts.contextSize.choices[size].title}
        description={texts.contextSize.choices[size].help}
        pending={busy}
        onchange={() => onchange(size)}
      />
    {/each}
    {#if chosen !== undefined && chosen !== current}
      <div><Button variant="primary" onclick={() => void choose(chosen as ContextSize)}>{texts.contextSize.apply}</Button></div>
    {/if}
    {#if problem !== null}
      <p class="note problem" role="alert">{problem}</p>
    {/if}
  </fieldset>
{/if}

<style>
  .context-size {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    margin: var(--space-24) 0 0;
    padding: 0;
    border: 0;
  }

  legend {
    margin-bottom: var(--space-8);
    padding: 0;
  }

  .note {
    margin: 0;
    font-size: var(--text-small);
  }

  .problem {
    color: var(--color-danger);
  }
</style>
