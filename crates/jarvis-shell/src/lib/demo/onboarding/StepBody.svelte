<script lang="ts">
  // The body of one onboarding mockup, by step (JAR-255). The bodies are
  // split by the part of the first launch they show, so each stays short.
  import DownloadSteps from "./DownloadSteps.svelte";
  import SetupSteps from "./SetupSteps.svelte";
  import VoiceSteps from "./VoiceSteps.svelte";
  import type { StepKey } from "./data";

  let { step }: { step: StepKey } = $props();

  const setup = ["bienvenue", "machine", "modele", "erreur_gpu", "erreur_vram"] as const;
  const voice = ["langue_voix", "micro", "erreur_micro"] as const;
</script>

{#if setup.includes(step as (typeof setup)[number])}
  <SetupSteps {step} />
{:else if voice.includes(step as (typeof voice)[number])}
  <VoiceSteps {step} />
{:else}
  <DownloadSteps {step} />
{/if}
