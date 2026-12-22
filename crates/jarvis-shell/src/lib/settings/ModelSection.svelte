<script lang="ts">
  // The model section (mockup `Reglages`): one radio card per
  // profile of `profile.list`, `profile.select` on a choice, and the screen
  // follows the core: `profile.changed` moves « Actif », `model.health`
  // says the server restarts, `telemetry.tick` gives the graphics memory.
  // Below the profiles, « Lecture de l'écran » restarts the server too.
  // The HUD decides nothing: a refusal puts the choice back where the core
  // says it is.
  import type { Send } from "../bridge/send";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { ModelProfile } from "../protocol/ModelProfile";
  import type { ModelProfileId } from "../protocol/ModelProfileId";
  import type { HudState } from "../stores/hud";
  import { texts } from "../texts";
  import { machineView } from "../screens/journey/machine";
  import Button from "../ui/Button.svelte";
  import ProgressBar from "../ui/ProgressBar.svelte";
  import RadioCard from "../ui/RadioCard.svelte";
  import StatusBadge from "../ui/StatusBadge.svelte";
  import { modelStatus, profileCard, refusalText } from "./model";
  import ScreenReadingRow from "./ScreenReadingRow.svelte";

  let { hud, send }: { hud: HudState; send: Send } = $props();

  type Listed = { kind: "loading" } | { kind: "failed" } | { kind: "ready"; profiles: ModelProfile[]; active: ModelProfileId };

  let listed = $state<Listed>({ kind: "loading" });
  /** The profile asked for and accepted, until the core says it runs. */
  let pending: ModelProfileId | null = $state(null);
  let refusal: string | null = $state(null);

  // The last `profile.changed` is newer than the list's answer: events only
  // reach the store once the core publishes them.
  const active = $derived(hud.profile ?? (listed.kind === "ready" ? listed.active : null));
  // The catalogue the core sends with the journey's state, kept after it:
  // a profile of it shows as the model step shows it (ADR-0087).
  const catalogue = $derived(hud.onboarding?.models ?? []);
  const cards = $derived(
    listed.kind === "ready" ? listed.profiles.map((profile) => profileCard(profile, catalogue)) : [],
  );
  const status = $derived(modelStatus(hud.model));
  const machine = $derived(hud.onboarding?.machine ?? null);
  const graphics = $derived(machineView(machine));
  const recommended = $derived(cards.find(card => card.value === machine?.proposedProfile));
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
      return refuse(texts.model.refused.unreachable);
    }
    if (outcome.status === "rejected") return refuse(refusalText(outcome.error));
    restarting = false;
    pending = profile === active ? null : profile;
  }

  /**
   * Arrow keys move between radios and check each one on the way: reading
   * the cards must not restart the model at every key. They only move the
   * choice; Enter or « Utiliser ce modèle » applies it, a click applies it
   * at once.
   */
  function onkeydown(event: KeyboardEvent): void {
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

  function refuse(text: string): void {
    refusal = text;
    chosen = pending ?? active ?? undefined;
  }

  void load();
</script>

<section aria-labelledby="model-title">
  <h2 id="model-title" class="text-title">{texts.model.title}</h2>

  {#if graphics}
    {#if machine?.card?.name}
      <p class="note">{texts.journey.machine.parts.card} · {machine.card.name}</p>
    {/if}
    {#each graphics.advice as advice (advice)}
      <p class="note">{advice}</p>
    {/each}
    {#if recommended && recommended.value !== active}
      <p class="note">{texts.journey.machine.suggestion(recommended.title)}</p>
    {/if}
  {/if}

  {#if listed.kind === "loading"}
    <p class="note" role="status">{texts.model.loading}</p>
  {:else if listed.kind === "failed"}
    <p class="note problem" role="alert">{texts.model.loadFailed}</p>
    <Button onclick={() => void load()}>{texts.model.retry}</Button>
  {:else}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <fieldset {onkeydown}>
        <legend class="visually-hidden">{texts.model.legend}</legend>
        {#each cards as card (card.value)}
          <RadioCard
            name="model-profile"
            value={card.value}
            bind:group={chosen}
            title={card.title}
            description={card.description}
            onchange={() => onchange(card.value)}
          >
            {#snippet aside()}
              {#if card.value === active}
                <StatusBadge badge="active" />
              {:else if card.value === pending}
                <StatusBadge badge="working" />
              {/if}
            {/snippet}
          </RadioCard>
        {/each}
    </fieldset>
    {#if chosen !== undefined && chosen !== (pending ?? active)}
      <div class="apply">
        <Button variant="primary" onclick={() => void select(chosen as ModelProfileId)}>{texts.model.apply}</Button>
      </div>
    {/if}
  {/if}

  <ScreenReadingRow settings={hud.settings} {send} />

  <div class="live" role="status">
    {#if refusal !== null}
      <p class="note problem">{refusal}</p>
    {/if}
    {#if status?.kind === "progress"}
      <p class="note">{status.text}</p>
      <ProgressBar label={status.text} value={status.share} />
    {:else if status?.kind === "problem"}
      <p class="note problem">{status.text}</p>
    {/if}
  </div>
</section>

<style>
  h2 {
    margin: 0;
  }


  fieldset {
    display: flex;
    flex-direction: column;
    gap: var(--space-10);
    margin: 0;
    padding: 0;
    border: 0;
  }

  .note {
    margin: var(--space-16) 0 0;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .problem {
    color: var(--color-danger);
  }

  .apply {
    margin-top: var(--space-16);
  }

  .live :global([role="progressbar"]) {
    margin-top: var(--space-8);
  }
</style>
