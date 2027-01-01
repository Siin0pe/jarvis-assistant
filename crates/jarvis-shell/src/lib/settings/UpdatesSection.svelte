<script lang="ts">
  // « Mises à jour » (mockup `MiseAJour`): the version that runs,
  // what the core reports of the update (checking, downloading, ready,
  // installed, failed, unavailable), « Redémarrer et installer », the link
  // to the project's releases, and « Vérifier automatiquement ». The section
  // only reads `update.state`, the first snapshot's version and
  // `CoreSettings.autoUpdateCheck`, and acts through `update.check`,
  // `update.install` and `settings.update` (ADR-0247, ADR-0249). The beta
  // channel and « Installer au prochain redémarrage » are not shown: the
  // first is not offered, the second has no setting.
  import { untrack } from "svelte";
  import { externalClick } from "../bridge/external";
  import type { Send } from "../bridge/send";
  import type { CoreSettings } from "../protocol/CoreSettings";
  import type { HudState } from "../stores/hud";
  import { type Sentence, texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import CoreSwitch from "../ui/CoreSwitch.svelte";
  import ProgressBar from "../ui/ProgressBar.svelte";
  import Row from "../ui/Row.svelte";
  import Message from "../ui/Message.svelte";
  import {
    checkedAtText,
    commandRefusal,
    downloadProgress,
    noteBlocks,
    RELEASES_URL,
    settingsRefusal,
    sizeText,
  } from "./updates";

  let { hud, send }: { hud: HudState; send: Send } = $props();

  type Loaded = { kind: "loading" } | { kind: "failed" } | { kind: "ready"; settings: CoreSettings };

  let loaded = $state<Loaded>({ kind: "loading" });
  /** The automatic check sent and accepted, shown until the core reports a newer revision. */
  let asked = $state<{ autoUpdateCheck: boolean; revision: number } | null>(null);
  /** A `settings.update` refused, or the core out of reach. */
  let refusal = $state<Sentence | null>(null);
  /** A `update.check` or `update.install` refused, or the core out of reach. */
  let commandError = $state<Sentence | null>(null);
  let pendingCheck = $state(false);
  let pendingInstall = $state(false);
  /** The automatic check is on its way: a second press would be sent at the old revision. */
  let pendingAutoCheck = $state(false);

  const update = $derived(hud.update);
  const version = $derived(hud.version);
  const core = $derived.by((): CoreSettings | null => {
    const fromHud = hud.settings;
    if (loaded.kind !== "ready") return fromHud;
    if (fromHud === null) return loaded.settings;
    return fromHud.revision >= loaded.settings.revision ? fromHud : loaded.settings;
  });
  const autoCheck = $derived.by(() => {
    if (core === null) return null;
    return asked !== null && core.revision <= asked.revision ? asked.autoUpdateCheck : core.autoUpdateCheck;
  });
  const progress = $derived(update?.phase === "downloading" ? downloadProgress(update) : null);
  const notes = $derived.by(() => {
    if (update === null) return [];
    return update.phase === "ready" || update.phase === "installed" ? noteBlocks(update.notes) : [];
  });
  /** The core may be asked for a check: not while one or an install runs, nor on a build that cannot update. */
  const canCheck = $derived(
    update === null ||
      update.phase === "up_to_date" ||
      update.phase === "failed" ||
      update.phase === "installed",
  );
  /** The state's line, and what it adds under it. */
  const stateTitle = $derived.by(() => {
    switch (update?.phase) {
      case undefined:
        return texts.updates.unknown;
      case "up_to_date":
        return texts.updates.upToDate;
      case "checking":
        return texts.updates.checking;
      case "downloading":
        return texts.updates.downloading(update.version);
      case "ready":
        return texts.updates.readyTitle(update.version);
      case "installed":
        return texts.updates.installedTitle(update.version);
      case "failed":
        return texts.updates.failedTitle;
      case "unavailable":
        return texts.updates.unavailableTitle;
    }
  });
  const stateHelp = $derived.by(() => {
    switch (update?.phase) {
      case "up_to_date":
        return update.checkedAtMs === null ? null : texts.updates.checkedAt(checkedAtText(update.checkedAtMs));
      case "downloading":
        return progress?.valueText ?? null;
      case "ready":
        return update.sizeBytes === null ? null : sizeText(update.sizeBytes);
      case "failed":
        return texts.updates.failedLine;
      default:
        return null;
    }
  });
  /** What a screen reader hears as the update moves on. */
  const announcement = $derived(
    update?.phase === "failed" ? `${stateTitle}. ${texts.updates.failedLine}` : stateTitle,
  );

  // A state event means the command it followed was heard; the button no
  // longer waits (a check that fails publishes `failed` too).
  $effect(() => {
    if (hud.update !== null) {
      untrack(() => {
        pendingCheck = false;
        pendingInstall = false;
      });
    }
  });

  async function loadSettings(): Promise<void> {
    if (loaded.kind !== "ready") loaded = { kind: "loading" };
    try {
      const read = await send({ type: "settings.get" });
      if (read.status === "settings") loaded = { kind: "ready", settings: read.settings };
      else if (loaded.kind !== "ready") loaded = { kind: "failed" };
    } catch {
      if (loaded.kind !== "ready") loaded = { kind: "failed" };
    }
  }

  async function setAutoCheck(on: boolean): Promise<void> {
    const base = core;
    if (base === null || pendingAutoCheck) return;
    pendingAutoCheck = true;
    refusal = null;
    let text: Sentence | null;
    try {
      const outcome = await send({ type: "settings.update", settings: { ...base, autoUpdateCheck: on } });
      text = outcome.status === "rejected" ? () => settingsRefusal(outcome.error) : null;
      if (outcome.status === "rejected" && outcome.error.code === "conflict") await loadSettings();
    } catch {
      text = () => texts.updates.refused.unreachable;
    }
    if (text === null) {
      asked = { autoUpdateCheck: on, revision: base.revision };
      // The revision went up: read it again, so the next change is sent at
      // the revision the core now holds.
      await loadSettings();
    } else {
      asked = null;
      refusal = text;
    }
    pendingAutoCheck = false;
  }

  async function checkNow(): Promise<void> {
    if (!canCheck || pendingCheck) return;
    commandError = null;
    pendingCheck = true;
    try {
      const outcome = await send({ type: "update.check" });
      if (outcome.status === "rejected") {
        const { error } = outcome;
        commandError = () => commandRefusal(error);
        pendingCheck = false;
      }
    } catch {
      commandError = () => texts.updates.refused.unreachable;
      pendingCheck = false;
    }
  }

  async function installNow(): Promise<void> {
    if (pendingInstall) return;
    commandError = null;
    pendingInstall = true;
    try {
      const outcome = await send({ type: "update.install" });
      if (outcome.status === "rejected") {
        const { error } = outcome;
        commandError = () => commandRefusal(error);
        pendingInstall = false;
      }
    } catch {
      commandError = () => texts.updates.refused.unreachable;
      pendingInstall = false;
    }
  }

  void loadSettings();
</script>

{#snippet notesOf(blocks: ReturnType<typeof noteBlocks>)}
  {#if blocks.length === 0}
    <p class="meta text-caption">{texts.updates.noNotes}</p>
  {:else}
    <div class="notes text-body">
      {#each blocks as block, index (index)}
        {#if block.kind === "list"}
          <ul>
            {#each block.items as item, itemIndex (itemIndex)}
              <li>{item}</li>
            {/each}
          </ul>
        {:else if block.kind === "heading"}
          <p class="notes-heading weight-semibold">{block.text}</p>
        {:else}
          <p>{block.text}</p>
        {/if}
      {/each}
    </div>
  {/if}
{/snippet}

<section aria-labelledby="updates-title">
  <h2 id="updates-title" class="text-title">{texts.updates.title}</h2>
  {#if version !== null}
    <p class="lead text-body">{texts.updates.currentVersion(version)}</p>
  {:else}
    <p class="lead text-body" role="status">{texts.updates.versionUnknown}</p>
  {/if}

  <p class="visually-hidden" role="status">{announcement}</p>

  <Row
    class="check"
    title={stateTitle}
    help={stateHelp}
    tone={update?.phase === "failed" ? "problem" : null}
    status={commandError?.() ?? null}
    problem
  >
    {#if update?.phase === "checking"}
      <ProgressBar label={texts.updates.checking} />
    {:else if update?.phase === "downloading" && progress !== null}
      <ProgressBar
        label={texts.updates.downloading(update.version)}
        value={progress.value}
        valueText={progress.valueText}
      />
    {/if}
    {#snippet actions(titleId)}
      {#if update?.phase === "ready"}
        <Button variant="primary" aria-describedby={titleId} aria-disabled={pendingInstall} onclick={() => void installNow()}>
          {pendingInstall ? texts.updates.installing : texts.updates.install}
        </Button>
      {:else if canCheck}
        <Button aria-disabled={pendingCheck} onclick={() => void checkNow()}>{texts.updates.check}</Button>
      {/if}
    {/snippet}
  </Row>
  {#if update?.phase === "ready" || update?.phase === "installed"}
    {@render notesOf(notes)}
  {/if}

  <div class="options">
    {#if autoCheck === null && loaded.kind === "failed"}
      <Message tone="error" role="alert">{texts.updates.settingsFailed}</Message>
      <Button size="compact" onclick={() => void loadSettings()}>{texts.updates.retry}</Button>
    {:else if autoCheck === null}
      <p class="note text-caption" role="status">{texts.updates.loadingSettings}</p>
    {:else}
      <Row title={texts.updates.autoCheck} status={refusal?.() ?? null} problem>
        {#snippet control(id, helpId)}
          <CoreSwitch {id} aria-describedby={helpId} checked={autoCheck} pending={pendingAutoCheck} onchange={(on) => void setAutoCheck(on)} />
        {/snippet}
      </Row>
    {/if}
  </div>

  <p class="footer text-caption">
    <a
      href={RELEASES_URL}
      target="_blank"
      rel="noopener noreferrer"
      onclick={externalClick(RELEASES_URL)}
      onauxclick={externalClick(RELEASES_URL)}>{texts.updates.allReleases}</a
    >
  </p>
</section>

<style>
  h2 {
    margin: 0;
  }

  :global(.check .track) {
    margin-top: var(--space-8);
  }

  .lead {
    margin: var(--space-16) 0 0;
    color: var(--color-text-muted);
  }

  .meta {
    margin: var(--space-12) 0 0;
    color: var(--color-text-muted);
  }

  .notes {
    padding: var(--space-12) 0;
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
    color: var(--color-text-muted);
  }

  .notes p,
  .notes ul {
    margin: 0;
  }

  .notes ul {
    padding-left: var(--space-16);
  }

  .notes ul + p,
  .notes p + p,
  .notes ul + ul {
    margin-top: var(--space-12);
  }

  .notes-heading {
    color: var(--color-text);
  }

  .footer {
    margin: var(--space-16) 0 0;
    color: var(--color-text-muted);
  }

  .footer a {
    color: var(--color-accent);
  }

  .note {
    margin: var(--space-12) 0 0;
    color: var(--color-text-muted);
  }
</style>
