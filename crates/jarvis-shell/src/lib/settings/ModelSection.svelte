<script lang="ts">
  // The model section (mockup `Reglages`): one radio card per profile of
  // `profile.list`, `profile.select` on a choice, and each card follows the
  // core: `models.state` for a catalogue profile's download, `model.health`
  // for loading or server failures, and « Actif » only once both the files
  // and the server are ready. Below the profiles, « Contexte », « Carte graphique » and
  // « Lecture de l'écran » restart the server too;
  // « Recherche des outils » does not. The HUD decides nothing: a refusal puts the
  // choice back where the core says it is.
  import type { Send } from "../bridge/send";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { ModelProfile } from "../protocol/ModelProfile";
  import type { ModelProfileId } from "../protocol/ModelProfileId";
  import ModelProgress from "../screens/ModelProgress.svelte";
  import { stillMotion } from "../still";
  import type { HudState } from "../stores/hud";
  import { type Sentence, texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import ProgressBar from "../ui/ProgressBar.svelte";
  import RadioCard from "../ui/RadioCard.svelte";
  import StatusBadge from "../ui/StatusBadge.svelte";
  import ContextSizeRow from "./ContextSizeRow.svelte";
  import { cardState, modelStatus, profileCard, profileFiles, refusalText } from "./model";
  import GraphicsRow from "./GraphicsRow.svelte";
  import ScreenReadingRow from "./ScreenReadingRow.svelte";
  import ToolSearchRow from "./ToolSearchRow.svelte";
  import Message from "../ui/Message.svelte";

  let { hud, send }: { hud: HudState; send: Send } = $props();

  type Listed = { kind: "loading" } | { kind: "failed" } | { kind: "ready"; profiles: ModelProfile[]; active: ModelProfileId };

  let listed = $state<Listed>({ kind: "loading" });
  /** The profile asked for and accepted, until the core says it runs. */
  let pending: ModelProfileId | null = $state(null);
  let refusal: Sentence | null = $state(null);
  /**
   * The active profile whose files we last saw downloading, paused or failed,
   * and the store's `modelRestarts` then: once they turn ready while the old
   * server still reports `ready`, we hold « Chargement du modèle… » until
   * that count moves. `null` when no server was `ready` then: a restart
   * already under way may be the only one, and its end is « Actif ».
   */
  let installing: { profile: ModelProfileId; restarts: number } | null = $state.raw(null);

  // The last `profile.changed` is newer than the list's answer: events only
  // reach the store once the core publishes them.
  const active = $derived(hud.profile ?? (listed.kind === "ready" ? listed.active : null));
  // The catalogue the core sends with the journey's state, kept after it:
  // a profile of it shows as the model step shows it.
  const catalogue = $derived(hud.onboarding?.models ?? []);
  const reducedMotion = $derived(hud.settings?.reducedMotion ?? false);
  const still = $derived(stillMotion(reducedMotion));
  // Built apart from the views: a progress report does not rebuild the cards' text.
  const cards = $derived(
    listed.kind === "ready"
      ? listed.profiles.map((profile) => ({ profile, card: profileCard(profile, catalogue) }))
      : [],
  );
  const cardViews = $derived(
    cards.map(({ profile, card }) => ({
      card,
      view: cardState(profile, {
        active,
        pending,
        health: hud.model,
        install: hud.models,
        awaitingRestart: installing?.profile === active && installing?.restarts === hud.modelRestarts,
      }),
    })),
  );
  const tracked = $derived(cardViews.map(({ view }) => view).find((view) => view.kind !== "idle" && view.kind !== "active"));
  const hasActive = $derived(cardViews.some(({ view }) => view.kind === "active"));
  /** The line under the cards, when no card says it; a download keeps the old server's failure here. */
  const status = $derived.by(() => {
    if (hasActive || tracked?.kind === "loading" || tracked?.kind === "problem") return null;
    const server = modelStatus(hud.model);
    return tracked !== undefined && server?.kind !== "problem" ? null : server;
  });
  /** Read aloud from a region already mounted: one inserted with its text is often missed. */
  const announcement = $derived(
    tracked?.kind === "checking"
      ? texts.model.checking
      : tracked?.kind === "loading" || tracked?.kind === "problem"
        ? tracked.text
        : "",
  );
  const brought = $derived(cards.some(({ profile }) => profile.name === active && profile.origin.kind === "brought"));
  /** The size the running model holds, as the telemetry reports it once it is ready. */
  const contextUsed = $derived(hud.model?.state === "ready" ? (hud.telemetry?.contextMaxTokens ?? null) : null);
  /**
   * The checked card: the core's choice, written over by a click until the
   * core answers, and set back to the core's choice on a refusal.
   */
  let chosen = $derived(pending ?? active ?? undefined);

  /** The server left `ready` since `pending` was accepted: its switch is under way. */
  let restarting = false;
  /** The last change of the cards came from an arrow key: it only moves the choice. */
  let arrowed = false;

  // A switch ends with `profile.changed` when it worked; when it failed, the
  // core starts the previous profile again and says so in a notice, with no
  // `profile.changed` (`ProfileManager::switch`): the server's return to
  // `ready` (or its fall) after a restart ends the wait either way.
  $effect(() => {
    if (pending === null) return;
    const state = hud.model?.state;
    if (pending === active) pending = null;
    else if (state === "starting" || state === "downloading" || state === "stopped") restarting = true;
    else if (restarting && (state === "ready" || state === "down")) pending = null;
  });

  // Tracks when the active catalogue profile was actually seen installing so
  // the brief gap between `models.state` turning ready and `model.health`
  // leaving `ready` never flashes « Actif ».
  $effect(() => {
    if (listed.kind !== "ready") return;
    const profile = listed.profiles.find((p) => p.name === active);
    if (profile === undefined) return;
    const files = profileFiles(profile, hud.models);
    // An error with no file listed says nothing of this profile's files.
    if (files.kind === "install" && files.install.items.length > 0) {
      installing = hud.model?.state === "ready" ? { profile: profile.name, restarts: hud.modelRestarts } : null;
    }
  });

  async function load(): Promise<void> {
    listed = { kind: "loading" };
    try {
      const outcome = await send({ type: "profile.list" });
      listed = outcome.status === "profiles" ? { kind: "ready", profiles: outcome.profiles, active: outcome.active } : { kind: "failed" };
    } catch {
      listed = { kind: "failed" };
    }
  }

  async function select(profile: ModelProfileId): Promise<void> {
    refusal = null;
    let outcome: CommandOutcome;
    try {
      outcome = await send({ type: "profile.select", profile });
    } catch {
      return refuse(() => texts.model.refused.unreachable);
    }
    if (outcome.status === "rejected") return refuse(() => refusalText(outcome.error));
    restarting = false;
    pending = profile === active ? null : profile;
  }

  /**
   * Arrow keys move between radios and check each one on the way: reading
   * the cards must not restart the model at every key. They only move the
   * choice; Enter or « Utiliser ce modèle » applies it, a click applies it
   * at once. Only radio inputs are handled, so Enter on buttons inside
   * `ModelProgress` still operates those buttons.
   */
  function onkeydown(event: KeyboardEvent): void {
    if (!(event.target instanceof HTMLInputElement) || event.target.type !== "radio") return;
    if (event.key.startsWith("Arrow")) arrowed = true;
    else if (event.key === "Enter" && chosen !== undefined && chosen !== (pending ?? active)) {
      event.preventDefault();
      void select(chosen);
    }
  }

  function onchange(profile: ModelProfileId): void {
    if (arrowed) {
      arrowed = false;
      return;
    }
    void select(profile);
  }

  function refuse(text: Sentence): void {
    refusal = text;
    chosen = pending ?? active ?? undefined;
  }

  void load();
</script>

<section aria-labelledby="model-title">
  <h2 id="model-title" class="text-title">{texts.model.title}</h2>

  {#if listed.kind === "loading"}
    <p class="note text-caption" role="status">{texts.model.loading}</p>
  {:else if listed.kind === "failed"}
    <Message tone="error" class="section-problem" role="alert">{texts.model.loadFailed}</Message>
    <Button onclick={() => void load()}>{texts.model.retry}</Button>
  {:else}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions (the group reads the keys of its controls) -->
    <fieldset {onkeydown}>
      <legend class="visually-hidden">{texts.model.legend}</legend>
      {#each cardViews as { card, view } (card.value)}
        <div class="choice">
          <RadioCard
            name="model-profile"
            value={card.value}
            bind:group={chosen}
            title={card.title}
            description={card.description}
            onchange={() => onchange(card.value)}
          >
            {#snippet aside()}
              {#if view.kind === "active"}
                <StatusBadge badge="active" />
              {:else if view.kind === "pending" || view.kind === "checking" || view.kind === "loading"}
                <StatusBadge badge="working" {still} />
              {:else if view.kind === "downloading"}
                <StatusBadge badge={view.badge} still={still || view.badge !== "working"} />
              {:else if view.kind === "problem"}
                <StatusBadge badge="error" />
              {/if}
            {/snippet}
          </RadioCard>
          {#if view.kind === "checking"}
            <div class="detail">
              <p class="note text-caption">{texts.model.checking}</p>
            </div>
          {:else if view.kind === "downloading"}
            <div class="detail">
              <ModelProgress
                install={view.install}
                {send}
                {reducedMotion}
                compact={true}
              />
            </div>
          {:else if view.kind === "loading"}
            <div class="detail">
              <p class="note text-caption">{view.text}</p>
              <ProgressBar label={view.text} value={view.share} {still} />
            </div>
          {:else if view.kind === "problem"}
            <div class="detail">
              <Message tone="error" class="section-problem">{view.text}</Message>
            </div>
          {/if}
        </div>
      {/each}
    </fieldset>
    {#if chosen !== undefined && chosen !== (pending ?? active)}
      <div class="apply">
        <Button variant="primary" onclick={() => void select(chosen as ModelProfileId)}>{texts.model.apply}</Button>
      </div>
    {/if}
  {/if}

  <ContextSizeRow settings={hud.settings} {send} used={contextUsed} {brought} />
  <GraphicsRow settings={hud.settings} {send} />
  <ScreenReadingRow settings={hud.settings} {send} />
  <ToolSearchRow settings={hud.settings} {send} />

  <div class="live" role="status">
    <p class="visually-hidden">{announcement}</p>
    {#if refusal !== null}
      <Message tone="error" class="section-problem">{refusal()}</Message>
    {/if}
    {#if status?.kind === "progress"}
      <p class="note text-caption">{status.text}</p>
      <ProgressBar label={status.text} value={status.share} {still} />
    {:else if status?.kind === "problem"}
      <Message tone="error" class="section-problem">{status.text}</Message>
    {/if}
  </div>
</section>

<style>
  h2 {
    margin: 0 0 var(--space-16);
  }

  fieldset {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    margin: 0 0 var(--space-8);
    padding: 0;
    border: 0;
  }

  .choice {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }

  .detail {
    padding: var(--space-12) var(--space-16);
    border-left: var(--stroke-hairline) solid var(--color-line);
    margin-left: var(--space-8);
  }

  .detail .note {
    margin: 0;
  }

  .detail :global([role="progressbar"]) {
    margin-top: var(--space-8);
  }

  .note {
    margin: var(--space-16) 0 0;
    color: var(--color-text-muted);
  }

  :global(.section-problem) {
    margin: var(--space-16) 0 0;
  }

  .detail :global(.section-problem) {
    margin: 0;
  }

  .apply {
    margin-top: var(--space-16);
  }

  .live :global([role="progressbar"]) {
    margin-top: var(--space-8);
  }
</style>
