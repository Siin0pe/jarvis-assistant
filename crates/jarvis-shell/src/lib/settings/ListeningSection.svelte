<script lang="ts">
  // The listening section (mockup `EcouteMemoire`, left column):
  // the three spoken commands with their keys (`shortcut.list`, then
  // `shortcuts.state`), « Modifier » sending `shortcut.set`, and the
  // automatic pause (`autoPauseMs`, through `SettingChoice`) and the
  // recognition model (`RecognitionRow`). The screen
  // follows the core: accepted keys show until the core reports its state,
  // a refusal is shown as the core gives it, and nothing is checked here.
  import { untrack } from "svelte";
  import type { Send } from "../bridge/send";
  import type { ShortcutAction } from "../protocol/ShortcutAction";
  import type { ShortcutStatus } from "../protocol/ShortcutStatus";
  import { keyLabels } from "../keys";
  import { currentKeySystem } from "../platform";
  import type { HudState } from "../stores/hud";
  import { type Sentence, texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import Select from "../ui/Select.svelte";
  import Row from "../ui/Row.svelte";
  import RecognitionRow from "./RecognitionRow.svelte";
  import ShortcutCard from "./ShortcutCard.svelte";
  import Message from "../ui/Message.svelte";
  import { SettingChoice } from "./choice.svelte";
  import { ACTIONS, autoPauseOptions, settingsRefusal, shortcutOf, shortcutRefusal } from "./listening";

  let { hud, send }: { hud: HudState; send: Send } = $props();

  const system = currentKeySystem();

  type Loaded<T> = { kind: "loading" } | { kind: "failed" } | { kind: "ready"; value: T };

  let listed = $state<Loaded<ShortcutStatus[]>>({ kind: "loading" });
  /** Keys the core accepted, shown until it reports its shortcuts again. */
  let accepted = $state<Partial<Record<ShortcutAction, string>>>({});
  /** The last change of keys, read by a screen reader. */
  let announced = $state("");

  // The section stays mounted on one core: `send` never changes.
  // svelte-ignore state_referenced_locally (the first value alone is meant)
  const choice = new SettingChoice<"autoPauseMs", number>(
    send,
    () => hud.settings,
    (settings, autoPauseMs) => ({ ...settings, autoPauseMs }),
    {
      get unreachable() {
        return texts.listening.autoPause.unreachable;
      },
      refusal: settingsRefusal,
    },
  );
  // The core publishes `shortcuts.state` at each change: once it did, the
  // store holds the newest state, newer than any list answer.
  const statuses = $derived(hud.shortcuts ?? (listed.kind === "ready" ? listed.value : null));
  const autoPause = $derived(choice.shown?.autoPauseMs ?? null);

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
    void choice.load();
    announced = texts.listening.changed(texts.listening.commands[action].say, keyLabels(keys, system).join(" + "));
    return null;
  }

  async function setAutoPause(ms: number): Promise<void> {
    if (!Number.isNaN(ms)) await choice.choose("autoPauseMs", ms);
  }

  void loadShortcuts();
  void choice.load();
</script>

<section aria-labelledby="listening-title" aria-busy={statuses === null && listed.kind === "loading"}>
  <h2 id="listening-title" class="text-title">{texts.listening.title}</h2>

  {#if statuses === null && listed.kind === "failed"}
    <Message tone="error" class="listening-problem" role="alert">{texts.listening.loadFailed}</Message>
    <Button onclick={() => void loadShortcuts()}>{texts.listening.retry}</Button>
  {:else if statuses === null}
    <p class="note text-caption" role="status">{texts.listening.loading}</p>
  {/if}
  <div class="commands">
    {#each ACTIONS as action (action)}
      <ShortcutCard {action} shortcut={shortcutOf(statuses, action, accepted)} onkeys={(keys) => setKeys(action, keys)} />
    {/each}
  </div>
  <p class="visually-hidden" role="status">{announced}</p>

  <div>
    <Row title={texts.listening.autoPause.label}>
      {#snippet control(id)}
        {#if autoPause !== null}
          {#key choice.refusals}
            <Select
              {id}
              options={autoPauseOptions(autoPause)}
              value={String(autoPause)}
              onchange={(event) => void setAutoPause(Number((event.currentTarget as HTMLSelectElement).value))}
            />
          {/key}
        {:else if choice.failed}
          <Button size="compact" onclick={() => void choice.load()}>{texts.listening.retry}</Button>
        {/if}
      {/snippet}
    </Row>
    <RecognitionRow
      settings={hud.settings}
      models={hud.models}
      {send}
      recommended={hud.onboarding?.machine?.recommendedRecognition ?? null}
    />
  </div>
  <div class="live" role="status">
    {#if choice.problem !== null}
      <Message tone="error" class="listening-problem">{choice.problem.text}</Message>
    {:else if autoPause === null && choice.failed}
      <Message tone="error" class="listening-problem">{texts.listening.autoPause.loadFailed}</Message>
    {/if}
  </div>
</section>

<style>
  h2 {
    margin: 0 0 var(--space-16);
  }

  .note {
    margin: var(--space-16) 0 0;
    color: var(--color-text-muted);
  }

  :global(.listening-problem) {
    margin: var(--space-16) 0 0;
  }
</style>
