<script lang="ts">
  // The language and voice step, the microphone and wake-word step, and the
  // microphone error (JAR-255). Static: the choices live in the page, no
  // command leaves it, and the sound of the trial is not played. Dev only.
  import Button from "../../ui/Button.svelte";
  import RadioCard from "../../ui/RadioCard.svelte";
  import Select from "../../ui/Select.svelte";
  import { MICROPHONES, type StepKey } from "./data";

  let { step }: { step: StepKey } = $props();

  /** French is preselected, as the product's first language. */
  let language = $state("fr");
  let microphone = $state(MICROPHONES[0]);
  let previewed = $state(false);

  const microphoneOptions = MICROPHONES.map((name) => ({ value: name, label: name }));
  const bars = Array.from({ length: 12 }, (_, index) => index);
  /** The meter's example level: 7 of 12 bars. */
  const lit = 7;
</script>

{#if step === "langue_voix"}
  <fieldset class="ob-fieldset">
    <legend class="ob-label">Langue de Jarvis</legend>
    <div class="ob-grid">
      <RadioCard
        name="langue"
        value="fr"
        bind:group={language}
        title="Français (exemple)"
        description="Les textes, les réponses et les commandes sont en français."
      />
      <RadioCard
        name="langue"
        value="en"
        bind:group={language}
        title="English (exemple)"
        description="Texts, answers and commands are in English."
      />
    </div>
  </fieldset>

  <div class="ob-voice">
    <div>
      <p class="ob-label">Voix</p>
      <p class="ob-voice-name">{language === "fr" ? "Voix française (exemple)" : "Voix anglaise (exemple)"}</p>
      <p class="ob-note">Elle lit les réponses à voix haute. La voix est calculée sur cet ordinateur.</p>
    </div>
    <Button size="compact" onclick={() => (previewed = true)}>Écouter un exemple</Button>
  </div>
  <p class="ob-note" role="status">{previewed ? "Le son ne se joue pas dans cette maquette." : ""}</p>
{:else if step === "micro"}
  <div class="ob-field">
    <label class="ob-label" for="mockup-micro">Micro</label>
    <Select id="mockup-micro" options={microphoneOptions} bind:value={microphone} />
  </div>

  <div class="ob-meter-head">
    <span class="ob-label">Niveau</span>
    <span class="text-caption num">62 % (exemple)</span>
  </div>
  <div
    class="ob-meter"
    role="meter"
    aria-label="Niveau du micro (exemple)"
    aria-valuemin={0}
    aria-valuemax={100}
    aria-valuenow={62}
    aria-valuetext="62 % (exemple)"
  >
    {#each bars as bar (bar)}
      <span class:ob-on={bar < lit}></span>
    {/each}
  </div>

  <div class="ob-wake">
    <div>
      <p class="ob-label">Réveil</p>
      <p class="ob-wake-title">Dis « Jarvis »</p>
      <p class="ob-note">Aucun enrôlement : le mot-clé marche pour tout le monde, sans vérificateur.</p>
    </div>
    <p class="ob-heard" role="status"><span aria-hidden="true">✓</span> Mot-clé entendu (exemple)</p>
  </div>
{:else if step === "erreur_micro"}
  <div class="ob-alert">
    <p class="ob-alert-title">Aucun micro</p>
    <p>Branche un micro, puis réessaie : le système le verra sans redémarrer Jarvis.</p>
  </div>
  <p class="ob-note">
    Sans micro, Jarvis reste utilisable à la saisie clavier. Tu pourras en brancher un plus tard, dans les réglages.
  </p>
{/if}
