<script lang="ts">
// The settings' « Dossier des modèles » row: the folder in use, its size,
// opening it, moving the models to another folder with progress and cancel,
// and the missing-disk actions. It sends `modelsFolder.*` and shows what the
// core reports; `modelsFolder.state` follows each step.

import { onDestroy, untrack } from "svelte";
import type { Send } from "../bridge/send";
import type { ModelsFolderState } from "../protocol/ModelsFolderState";
import type { HudState } from "../stores/hud";
import { stillMotion } from "../still";
import { type Sentence, texts } from "../texts";
import Button from "../ui/Button.svelte";
import ProgressBar from "../ui/ProgressBar.svelte";
import { volumeText } from "../screens/volume";
import type { PickFolder } from "./models-folder";
import { pickFolder, refusalText } from "./models-folder";

let {
  hud,
  send,
  pick = pickFolder,
}: {
  /** The HUD's store: `modelsFolder.state` events land in `modelsFolder`. */
  hud: HudState;
  /** Sends the row's commands to the core. */
  send: Send;
  /** The system's folder picker; a test gives a fake. */
  pick?: PickFolder;
} = $props();

/** The state as last read by `modelsFolder.check` or received in an event. */
let shown = $state<ModelsFolderState | null>(null);
/** The destination checked before a move, for its free and needed bytes. */
let plan = $state<{ folder: string; neededBytes: number; freeBytes: number | null } | null>(null);
/** The state read by the last check, before the event says otherwise. */
let loading = $state(true);
let readFailed = $state(false);
let problem = $state<Sentence | null>(null);
let busy = $state(false);
let seen: ModelsFolderState | null = null;
let checkGen = 0;
let seenReload = untrack(() => hud.reloaded);
/** The event already stored at mount, which the first check is newer than. */
const stored = untrack(() => hud.modelsFolder);

const info = $derived(shown?.folder ?? null);
const moving = $derived.by(() => {
  const move = shown?.moving;
  return move?.phase === "moving" ? move : null;
});
const restarting = $derived.by(() => {
  const move = shown?.moving;
  return move?.phase === "restarting" ? move : null;
});
const missing = $derived(info !== null && !info.present);
const still = $derived(stillMotion(hud.settings?.reducedMotion ?? false));
const progress = $derived(
  moving === null || moving.totalBytes === 0
    ? undefined
    : moving.doneBytes / moving.totalBytes,
);
const failure = $derived.by(() => {
  const move = shown?.moving;
  if (move?.phase !== "failed") return null;
  return texts.modelsFolder.failures[move.failure];
});
const cancelled = $derived(shown?.moving.phase === "cancelled");
const blocked = $derived(busy || moving !== null || restarting !== null);
const announcement = $derived.by(() => {
  if (loading && shown === null) return texts.modelsFolder.loading;
  if (readFailed) return texts.modelsFolder.loadFailed;
  if (problem !== null) return problem();
  if (moving !== null) return texts.modelsFolder.moving(moving.destination);
  if (restarting !== null) return texts.modelsFolder.restarting;
  if (cancelled) return texts.modelsFolder.cancelled;
  if (failure !== null) return `${texts.modelsFolder.failed} ${failure}`;
  return "";
});

$effect(() => {
  const event = hud.modelsFolder;
  if (event === null || event === seen) return;
  seen = event;
  // A check still on its way answers with an older state than this event.
  if (event !== stored) checkGen += 1;
  shown = event;
  loading = false;
  readFailed = false;
  if (event.moving.phase === "moving") {
    if (plan !== null && plan.folder !== event.moving.destination) plan = null;
  } else if (event.moving.phase === "cancelled" || event.moving.phase === "failed") {
    plan = null;
  }
});

// After lost events, the store cleared `modelsFolder`: read the folder again
// without flashing the loading state.
$effect(() => {
  const reloaded = hud.reloaded;
  if (reloaded === null || reloaded === seenReload) return;
  seenReload = reloaded;
  untrack(() => {
    seen = null;
    void check(null, true);
  });
});

onDestroy(() => {
  checkGen += 1;
});

async function check(folder: string | null, refresh = false): Promise<void> {
  const gen = ++checkGen;
  if (!refresh) {
    loading = true;
    readFailed = false;
    problem = null;
  }
  try {
    const outcome = await send({ type: "modelsFolder.check", folder });
    if (gen !== checkGen) return;
    if (outcome.status === "models_folder") {
      shown = outcome.check.state;
      readFailed = false;
      // A refresh keeps the space line of the move still under way.
      const { moving } = outcome.check.state;
      if (!refresh || moving.phase !== "moving" || moving.destination !== plan?.folder) plan = null;
    } else if (outcome.status === "rejected") {
      if (!refresh || shown === null) problem = () => refusalText(outcome.error);
      if (shown === null) readFailed = true;
    } else if (shown === null) {
      readFailed = true;
    }
  } catch {
    if (gen === checkGen && shown === null) readFailed = true;
  } finally {
    if (gen === checkGen) loading = false;
  }
}

async function open(): Promise<void> {
  problem = null;
  let accepted = false;
  try {
    accepted = (await send({ type: "folder.open", folder: "models" })).status === "accepted";
  } catch {
    accepted = false;
  }
  if (!accepted) problem = () => texts.modelsFolder.openFailed;
}

async function move(folder: string | null): Promise<void> {
  if (blocked) return;
  busy = true;
  problem = null;
  try {
    const checked = await send({ type: "modelsFolder.check", folder });
    if (checked.status !== "models_folder") {
      problem =
        checked.status === "rejected" ? () => refusalText(checked.error) : () => texts.modelsFolder.refused;
      return;
    }
    const destination = checked.check.destination;
    if (destination !== null && destination.failure !== null) {
      plan = null;
      const { failure } = destination;
      problem = () => texts.modelsFolder.failures[failure];
      return;
    }
    plan =
      destination === null
        ? null
        : {
            folder: destination.folder,
            neededBytes: destination.neededBytes,
            freeBytes: destination.freeBytes,
          };
    const outcome = await send({ type: "modelsFolder.move", folder });
    if (outcome.status === "rejected") problem = () => refusalText(outcome.error);
    else if (outcome.status !== "accepted") problem = () => texts.modelsFolder.refused;
  } catch {
    problem = () => texts.modelsFolder.unreachable;
  } finally {
    busy = false;
  }
}

async function choose(): Promise<void> {
  if (blocked) return;
  let picked: string | null;
  try {
    picked = await pick();
  } catch {
    problem = () => texts.modelsFolder.refused;
    return;
  }
  if (picked !== null) await move(picked);
}

async function cancel(): Promise<void> {
  if (busy) return;
  busy = true;
  problem = null;
  try {
    const outcome = await send({ type: "modelsFolder.cancel" });
    if (outcome.status === "rejected") problem = () => texts.modelsFolder.cancelFailed;
  } catch {
    problem = () => texts.modelsFolder.cancelFailed;
  } finally {
    busy = false;
  }
}

void check(null);
</script>

<div class="row models-folder">
  <div class="text">
    <span class="label">{texts.modelsFolder.title}</span>
    {#if loading && shown === null}
      <p class="note">{texts.modelsFolder.loading}</p>
    {:else if readFailed}
      <p class="problem" role="alert">{texts.modelsFolder.loadFailed}</p>
    {:else if info !== null}
      <p class="path">{info.folder}</p>
      <p class="note">
        {texts.modelsFolder.size(
          volumeText(info.sizeBytes),
          info.freeBytes === null ? null : volumeText(info.freeBytes),
        )}
      </p>
      {#if missing}
        <p class="note problem">{texts.modelsFolder.missing}</p>
      {/if}
      {#if moving !== null}
        <p class="status">{texts.modelsFolder.moving(moving.destination)}</p>
        {#if plan !== null}
          <p class="note">
            {texts.modelsFolder.places(
              volumeText(plan.neededBytes),
              plan.freeBytes === null ? null : volumeText(plan.freeBytes),
            )}
          </p>
        {/if}
        <p class="note">
          {texts.modelsFolder.progress(volumeText(moving.doneBytes), volumeText(moving.totalBytes))}
        </p>
        <ProgressBar
          label={texts.modelsFolder.move}
          value={progress}
          valueText={texts.modelsFolder.progress(volumeText(moving.doneBytes), volumeText(moving.totalBytes))}
          {still}
        />
      {:else if restarting !== null}
        <p class="status">{texts.modelsFolder.restarting}</p>
      {:else if cancelled}
        <p class="status">{texts.modelsFolder.cancelled}</p>
      {:else if failure !== null}
        <p class="status problem">{texts.modelsFolder.failed} {failure}</p>
      {/if}
    {/if}
    <p class="status problem">{problem?.() ?? ""}</p>
    <p class="visually-hidden" role="status">{announcement}</p>
  </div>
  <div class="actions">
    {#if readFailed}
      <Button size="compact" aria-disabled={busy} onclick={() => void check(null)}>
        {texts.modelsFolder.retry}
      </Button>
    {:else}
      <Button size="compact" aria-disabled={blocked} onclick={() => void open()}>
        {texts.modelsFolder.open}
      </Button>
      {#if missing}
        <Button size="compact" aria-disabled={busy} onclick={() => void check(null)}>
          {texts.modelsFolder.retry}
        </Button>
        <Button size="compact" aria-disabled={blocked} onclick={() => void choose()}>
          {texts.modelsFolder.other}
        </Button>
      {:else}
        <Button size="compact" aria-disabled={blocked} onclick={() => void choose()}>
          {texts.modelsFolder.move}
        </Button>
      {/if}
      {#if info !== null && !info.isDefault}
        <Button size="compact" aria-disabled={blocked} onclick={() => void move(null)}>
          {texts.modelsFolder.default}
        </Button>
      {/if}
      {#if moving !== null}
        <Button size="compact" aria-disabled={busy} onclick={() => void cancel()}>
          {texts.modelsFolder.cancel}
        </Button>
      {/if}
    {/if}
  </div>
</div>

<style>
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--space-16);
    align-items: start;
    padding: var(--space-16) 0;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .row:last-child {
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .text {
    min-width: 0;
  }

  .label {
    font-size: var(--text-heading);
    font-weight: var(--weight-semibold);
  }

  p {
    margin: 0;
  }

  .path {
    margin-top: var(--space-4);
    font-size: var(--text-small);
    overflow-wrap: anywhere;
  }

  .note,
  .status {
    margin-top: var(--space-4);
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .problem {
    color: var(--color-danger);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--space-8);
    max-width: 320px;
  }
</style>
