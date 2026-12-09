<script lang="ts">
  // « Mises à jour » (JAR-159, mockup `MiseAJour`): the version that runs,
  // what the core reports of the update (checking, downloading, ready,
  // installed, failed, unavailable), « Redémarrer et installer », the link
  // to the project's releases, and « Vérifier automatiquement ». The section
  // only reads `update.state`, the first snapshot's version and
  // `CoreSettings.autoUpdateCheck`, and acts through `update.check`,
  // `update.install` and `settings.update` (ADR-0005, ADR-0066). The beta
  // channel and « Installer au prochain redémarrage » are not shown: the
  // first is deferred by the human (2026-12-09), the second has no setting.
  import { untrack } from "svelte";
  import { externalClick } from "../bridge/external";
  import type { Send } from "../bridge/send";
  import type { CoreSettings } from "../protocol/CoreSettings";
  import type { HudState } from "../stores/hud";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import Checkbox from "../ui/Checkbox.svelte";
  import ProgressBar from "../ui/ProgressBar.svelte";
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
  let refusal = $state<string | null>(null);
  /** A `update.check` or `update.install` refused, or the core out of reach. */
  let commandError = $state<string | null>(null);
  /** Bumped to draw the checkbox again from the core's value after a refusal. */
  let resets = $state(0);
  let pendingCheck = $state(false);
  let pendingInstall = $state(false);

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
  /** What a screen reader hears as the update moves on. */
  const announcement = $derived.by(() => {
    if (update === null) return texts.updates.unknown;
    switch (update.phase) {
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
        return `${texts.updates.failedTitle} ${update.reason}`;
      case "unavailable":
        return `${texts.updates.unavailableTitle} ${update.reason}`;
    }
  });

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

  const checked = (event: Event) => (event.currentTarget as HTMLInputElement).checked;

  async function setAutoCheck(on: boolean): Promise<void> {
    const base = core;
    if (base === null) return;
    refusal = null;
    let text: string | null;
    try {
      const outcome = await send({ type: "settings.update", settings: { ...base, autoUpdateCheck: on } });
      text = outcome.status === "rejected" ? settingsRefusal(outcome.error) : null;
      if (outcome.status === "rejected" && outcome.error.code === "conflict") void loadSettings();
    } catch {
      text = texts.updates.refused.unreachable;
    }
    if (text === null) {
      asked = { autoUpdateCheck: on, revision: base.revision };
      // The revision went up: read it again, so the next change is sent at
      // the revision the core now holds.
      void loadSettings();
      return;
    }
    asked = null;
    refusal = text;
    resets += 1;
  }

  async function checkNow(): Promise<void> {
    if (!canCheck || pendingCheck) return;
    commandError = null;
    pendingCheck = true;
    try {
      const outcome = await send({ type: "update.check" });
      if (outcome.status === "rejected") {
        commandError = commandRefusal(outcome.error);
        pendingCheck = false;
      }
    } catch {
      commandError = texts.updates.refused.unreachable;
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
        commandError = commandRefusal(outcome.error);
        pendingInstall = false;
      }
    } catch {
      commandError = texts.updates.refused.unreachable;
      pendingInstall = false;
    }
  }

  void loadSettings();
</script>

{#snippet notesOf(blocks: ReturnType<typeof noteBlocks>)}
  {#if blocks.length === 0}
    <p class="meta">{texts.updates.noNotes}</p>
  {:else}
    <div class="notes">
      {#each blocks as block, index (index)}
        {#if block.kind === "list"}
          <ul>
            {#each block.items as item, itemIndex (itemIndex)}
              <li>{item}</li>
            {/each}
          </ul>
        {:else if block.kind === "heading"}
          <p class="notes-heading">{block.text}</p>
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
    <p class="lead">{texts.updates.currentVersion(version)}</p>
  {:else}
    <p class="lead" role="status">{texts.updates.versionUnknown}</p>
  {/if}

  <p class="visually-hidden" role="status">{announcement}</p>

  {#if update === null}
    <p class="state-line">{texts.updates.unknown}</p>
  {:else if update.phase === "checking"}
    <div class="state-card">
      <p class="state-title">{texts.updates.checking}</p>
      <p class="meta">{texts.updates.checkingHelp}</p>
      <ProgressBar label={texts.updates.checking} />
    </div>
  {:else if update.phase === "downloading" && progress !== null}
    <div class="state-card">
      <p class="state-title">{texts.updates.downloading(update.version)}</p>
      <ProgressBar
        label={texts.updates.downloading(update.version)}
        value={progress.value}
        valueText={progress.valueText}
      />
      <p class="meta">{progress.valueText}</p>
    </div>
  {:else if update.phase === "up_to_date"}
    <div class="state-card">
      <p class="state-title">{texts.updates.upToDate}</p>
      {#if update.checkedAtMs !== null}
        <p class="meta">{texts.updates.checkedAt(checkedAtText(update.checkedAtMs))}</p>
      {/if}
    </div>
  {:else if update.phase === "ready"}
    <div class="card">
      <div class="card-head">
        <div>
          <h3>{texts.updates.readyTitle(update.version)}</h3>
          <p class="meta">
            {texts.updates.readyLine(update.sizeBytes === null ? null : sizeText(update.sizeBytes))}
          </p>
        </div>
        <Button variant="primary" aria-disabled={pendingInstall} onclick={() => void installNow()}>
          {pendingInstall ? texts.updates.installing : texts.updates.install}
        </Button>
      </div>
      {@render notesOf(notes)}
    </div>
  {:else if update.phase === "installed"}
    <div class="card">
      <h3>{texts.updates.installedTitle(update.version)}</h3>
      <p class="meta">{texts.updates.installedLine}</p>
      {@render notesOf(notes)}
    </div>
  {:else if update.phase === "failed"}
    <div class="state-card problem-card">
      <p class="state-title">{texts.updates.failedTitle}</p>
      <p class="reason">{update.reason}</p>
    </div>
  {:else if update.phase === "unavailable"}
    <div class="state-card">
      <p class="state-title">{texts.updates.unavailableTitle}</p>
      <p class="reason">{update.reason}</p>
    </div>
  {/if}

  {#if canCheck}
    <div class="check">
      <Button aria-disabled={pendingCheck} onclick={() => void checkNow()}>{texts.updates.check}</Button>
    </div>
  {/if}

  <div class="options">
    {#if autoCheck === null && loaded.kind === "failed"}
      <p class="note problem" role="alert">{texts.updates.settingsFailed}</p>
      <Button size="compact" onclick={() => void loadSettings()}>{texts.updates.retry}</Button>
    {:else if autoCheck === null}
      <p class="note" role="status">{texts.updates.loadingSettings}</p>
    {:else}
      {#key resets}
        <Checkbox checked={autoCheck} onchange={(event) => void setAutoCheck(checked(event))}>
          <span class="row-text">
            <span>{texts.updates.autoCheck}</span>
            <span class="help">{texts.updates.autoCheckHelp}</span>
          </span>
        </Checkbox>
      {/key}
    {/if}
  </div>

  <p class="footer">
    {texts.updates.releases}
    <a
      href={RELEASES_URL}
      target="_blank"
      rel="noopener noreferrer"
      onclick={externalClick(RELEASES_URL)}
      onauxclick={externalClick(RELEASES_URL)}>{texts.updates.allReleases}</a
    >
  </p>

  <div class="live" role="status">
    {#if commandError !== null}
      <p class="note problem">{commandError}</p>
    {/if}
    {#if refusal !== null}
      <p class="note problem">{refusal}</p>
    {/if}
  </div>
</section>

<style>
  section {
    max-width: 760px;
  }

  h2 {
    margin: 0;
  }

  .lead {
    margin: var(--space-8) 0 var(--space-24);
    font-size: var(--text-lead);
    color: var(--color-text-muted);
  }

  .state-line {
    margin: 0;
    color: var(--color-text-muted);
  }

  .state-card,
  .card {
    padding: var(--space-20) var(--space-24);
    border: var(--stroke-hairline) solid var(--color-line-faint);
    border-radius: var(--radius);
    background: var(--color-surface-raised);
  }

  .state-card {
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
  }

  .problem-card {
    border-color: var(--color-danger-line);
  }

  .state-title {
    margin: 0;
    font-size: var(--text-section);
    font-weight: var(--weight-semibold);
  }

  .reason {
    margin: 0;
    color: var(--color-text-muted);
  }

  .card-head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: var(--space-24);
  }

  .card h3 {
    margin: 0;
    font-size: var(--text-section);
    font-weight: var(--weight-semibold);
  }

  .meta {
    margin: var(--space-4) 0 0;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .notes {
    margin-top: var(--space-20);
    font-size: var(--text-body);
    line-height: 1.7;
    color: var(--color-text-muted);
  }

  .notes p,
  .notes ul {
    margin: 0;
  }

  .notes ul {
    padding-left: var(--space-18);
  }

  .notes ul + p,
  .notes p + p,
  .notes ul + ul {
    margin-top: var(--space-12);
  }

  .notes-heading {
    font-weight: var(--weight-semibold);
    color: var(--color-text);
  }

  .check {
    margin-top: var(--space-20);
  }

  .options {
    margin-top: var(--space-32);
  }

  .row-text {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .help {
    font-size: var(--text-caption);
    color: var(--color-text-muted);
  }

  .footer {
    margin: var(--space-18) 0 0;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .footer a {
    color: var(--color-accent);
  }

  .note {
    margin: 0;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .problem {
    color: var(--color-danger);
  }

  .live {
    margin-top: var(--space-12);
  }
</style>
