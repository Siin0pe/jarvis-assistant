<script lang="ts">
  // « Lecture de l'écran » (`CoreSettings::screenReading`, ADR-0088): fast
  // or precise, each with its measured time. The choice is sent whole with
  // `settings.update` at the revision read last, shown until the core
  // reports a newer one, and the settings are read again after it; a
  // refusal puts the choice back where the core says it is. The core starts
  // the model again, and the section's line says so. Arrow keys only move
  // the choice, as the model cards do: Enter or « Utiliser cette lecture »
  // applies it, a click applies it at once.
  import type { Send } from "../bridge/send";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { CoreSettings } from "../protocol/CoreSettings";
  import type { ScreenReading } from "../protocol/ScreenReading";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import RadioCard from "../ui/RadioCard.svelte";
  import { newest } from "./revision";

  let { settings, send }: { settings: CoreSettings | null; send: Send } = $props();

  const READINGS: readonly ScreenReading[] = ["fast", "precise"];

  let read: CoreSettings | null = $state(null);
  /** The reading sent and accepted, shown until the core reports a newer revision. */
  let asked: { reading: ScreenReading; revision: number } | null = $state(null);
  let busy = $state(false);
  let problem: string | null = $state(null);

  const core = $derived(newest(read, settings));
  const current = $derived.by(() => {
    if (core === null) return null;
    return asked !== null && core.revision <= asked.revision ? asked.reading : core.screenReading;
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

  async function choose(reading: ScreenReading): Promise<void> {
    const base = core;
    if (base === null || busy || reading === current) return;
    busy = true;
    problem = null;
    let outcome: CommandOutcome;
    try {
      outcome = await send({ type: "settings.update", settings: { ...base, screenReading: reading } });
    } catch {
      outcome = { status: "rejected", error: { code: "unavailable", command: "settings.update" } };
      problem = texts.screenReading.unreachable;
    }
    busy = false;
    if (outcome.status === "accepted") {
      asked = { reading, revision: base.revision };
      void load();
      return;
    }
    if (outcome.status === "rejected" && outcome.error.code === "conflict") {
      problem = texts.screenReading.conflict;
      void load();
    } else {
      problem ??= texts.screenReading.other;
    }
    chosen = current ?? undefined;
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key.startsWith("Arrow")) arrowed = true;
    else if (event.key === "Enter" && chosen !== undefined && chosen !== current) {
      event.preventDefault();
      void choose(chosen as ScreenReading);
    }
  }

  function onchange(reading: ScreenReading): void {
    if (arrowed) {
      arrowed = false;
      return;
    }
    void choose(reading);
  }

  void load();
</script>

{#if core !== null}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <fieldset class="reading" {onkeydown}>
    <legend class="text-label">{texts.screenReading.title}</legend>
    {#each READINGS as reading (reading)}
      <RadioCard
        name="screen-reading"
        value={reading}
        bind:group={chosen}
        title={texts.screenReading.choices[reading].title}
        description={texts.screenReading.choices[reading].help}
        disabled={busy}
        onchange={() => onchange(reading)}
      />
    {/each}
    {#if chosen !== undefined && chosen !== current}
      <div><Button variant="primary" onclick={() => void choose(chosen as ScreenReading)}>{texts.screenReading.apply}</Button></div>
    {/if}
    {#if problem !== null}
      <p class="note problem" role="alert">{problem}</p>
    {/if}
  </fieldset>
{/if}

<style>
  .reading {
    display: flex;
    flex-direction: column;
    gap: var(--space-10);
    margin: var(--space-24) 0 0;
    padding: 0;
    border: 0;
  }

  legend {
    margin-bottom: var(--space-10);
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
