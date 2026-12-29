<script lang="ts">
  // The listening section (mockup `EcouteMemoire`, left column):
  // the three spoken commands with their keys (`shortcut.list`, then
  // `shortcuts.state`), « Modifier » sending `shortcut.set`, and the
  // automatic pause (`autoPauseMs`, by `settings.update`) and the
  // recognition model (`RecognitionRow`). The screen
  // follows the core: accepted keys show until the core reports its state,
  // a refusal is shown as the core gives it, and nothing is checked here.
  import { untrack } from "svelte";
  import type { Send } from "../bridge/send";
  import type { CoreSettings } from "../protocol/CoreSettings";
  import type { ShortcutAction } from "../protocol/ShortcutAction";
  import type { ShortcutStatus } from "../protocol/ShortcutStatus";
  import { keyLabels } from "../keys";
  import { currentKeySystem } from "../platform";
  import type { HudState } from "../stores/hud";
  import { type Sentence, texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import Select from "../ui/Select.svelte";
  import SettingRow from "../ui/SettingRow.svelte";
  import RecognitionRow from "./RecognitionRow.svelte";
  import ShortcutCard from "./ShortcutCard.svelte";
  import { ACTIONS, autoPauseOptions, settingsRefusal, shortcutOf, shortcutRefusal } from "./listening";
  import { newest } from "./revision";

  let { hud, send }: { hud: HudState; send: Send } = $props();

  const system = currentKeySystem();

  type Loaded<T> = { kind: "loading" } | { kind: "failed" } | { kind: "ready"; value: T };

  let listed = $state<Loaded<ShortcutStatus[]>>({ kind: "loading" });
  let read = $state<Loaded<CoreSettings>>({ kind: "loading" });
  /** Keys the core accepted, shown until it reports its shortcuts again. */
  let accepted = $state<Partial<Record<ShortcutAction, string>>>({});
  /** An automatic pause sent and accepted, shown until the core reports a newer revision. */
  let asked = $state<{ ms: number; revision: number } | null>(null);
  let pauseRefusal: Sentence | null = $state(null);
  /** The last change of keys, read by a screen reader. */
  let announced = $state("");
  /** Bumped to draw the list again from the core's value after a refusal. */
  let resets = $state(0);

  // The core publishes `shortcuts.state` at each change: once it did, the
  // store holds the newest state, newer than any list answer.
  const statuses = $derived(hud.shortcuts ?? (listed.kind === "ready" ? listed.value : null));
  const core = $derived(newest(read.kind === "ready" ? read.value : null, hud.settings));
  const autoPause = $derived.by(() => {
    if (core === null) return null;
    return asked !== null && core.revision <= asked.revision ? asked.ms : core.autoPauseMs;
  });

  $effect(() => {
    if (hud.shortcuts === null) return;
    untrack(() => (accepted = {}));
  });

  async function loadShortcuts(): Promise<void> {
    listed = { kind: "loading" };
    try {
      const outcome = await send({ type: "shortcut.list" });
      listed = outcome.status === "shortcuts" ? { kind: "ready", value: outcome.shortcuts } : { kind: "failed" };
    } catch {
      listed = { kind: "failed" };
    }
  }

  /** Reads the settings; a reading already shown stays until the answer. */
  async function loadSettings(): Promise<void> {
    if (read.kind !== "ready") read = { kind: "loading" };
    try {
      const outcome = await send({ type: "settings.get" });
      if (outcome.status === "settings") read = { kind: "ready", value: outcome.settings };
      else if (read.kind !== "ready") read = { kind: "failed" };
    } catch {
      if (read.kind !== "ready") read = { kind: "failed" };
    }
  }

  async function setKeys(action: ShortcutAction, keys: string): Promise<Sentence | null> {
    try {
      const outcome = await send({ type: "shortcut.set", action, keys });
      if (outcome.status === "rejected") return () => shortcutRefusal(outcome.error);
    } catch {
      return () => texts.listening.refused.unreachable;
    }
    // The shell reports its shortcuts before it answers: keys it already
    // reported need no overlay, which would hide its later state.
    if (hud.shortcuts?.find((s) => s.action === action)?.keys !== keys) accepted = { ...accepted, [action]: keys };
    // A new shortcut raises the settings' revision: read it again, or the
    // next settings.update would be refused as a conflict.
    void loadSettings();
    announced = texts.listening.changed(texts.listening.commands[action].say, keyLabels(keys, system).join(" + "));
    return null;
  }

  async function setAutoPause(ms: number): Promise<void> {
    const base = core;
    if (base === null || Number.isNaN(ms)) return;
    pauseRefusal = null;
    let refusal: Sentence | null;
    try {
      const outcome = await send({ type: "settings.update", settings: { ...base, autoPauseMs: ms } });
      refusal = outcome.status === "rejected" ? () => settingsRefusal(outcome.error) : null;
      if (outcome.status === "rejected" && outcome.error.code === "conflict") void loadSettings();
    } catch {
      refusal = () => texts.listening.autoPause.unreachable;
    }
    if (refusal === null) {
      asked = { ms, revision: base.revision };
      // The core's revision went up: read it again, so the next change is
      // sent at that revision even without its event.
      void loadSettings();
      return;
    }
    // A change accepted earlier stays shown: only this one was refused.
    pauseRefusal = refusal;
    resets += 1;
  }

  void loadShortcuts();
  void loadSettings();
</script>

<section aria-labelledby="listening-title" aria-busy={statuses === null && listed.kind === "loading"}>
  <h2 id="listening-title" class="text-title">{texts.listening.title}</h2>

  {#if statuses === null && listed.kind === "failed"}
    <p class="note problem" role="alert">{texts.listening.loadFailed}</p>
    <Button onclick={() => void loadShortcuts()}>{texts.listening.retry}</Button>
  {:else if statuses === null}
    <p class="note" role="status">{texts.listening.loading}</p>
  {/if}
  <div class="commands">
    {#each ACTIONS as action (action)}
      <ShortcutCard {action} shortcut={shortcutOf(statuses, action, accepted)} onkeys={(keys) => setKeys(action, keys)} />
    {/each}
  </div>
  <p class="visually-hidden" role="status">{announced}</p>

  <div class="rows">
    <SettingRow label={texts.listening.autoPause.label}>
      {#snippet control(id)}
        {#if autoPause !== null}
          {#key resets}
            <Select
              {id}
              options={autoPauseOptions(autoPause)}
              value={String(autoPause)}
              onchange={(event) => void setAutoPause(Number((event.currentTarget as HTMLSelectElement).value))}
            />
          {/key}
        {:else if read.kind === "failed"}
          <Button size="compact" onclick={() => void loadSettings()}>{texts.listening.retry}</Button>
        {/if}
      {/snippet}
    </SettingRow>
    <RecognitionRow
      settings={hud.settings}
      models={hud.models}
      {send}
      recommended={hud.onboarding?.machine?.recommendedRecognition ?? null}
    />
  </div>
  <div class="live" role="status">
    {#if pauseRefusal !== null}
      <p class="note problem">{pauseRefusal()}</p>
    {:else if core === null && read.kind === "failed"}
      <p class="note problem">{texts.listening.autoPause.loadFailed}</p>
    {/if}
  </div>
</section>

<style>
  h2 {
    margin: 0 0 var(--space-24);
  }

  .commands {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }

  .rows {
    margin-top: var(--space-16);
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
