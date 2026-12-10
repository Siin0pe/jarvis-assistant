<script lang="ts">
  // A status word: « Actif », « Prêt » (success), « En attente » (muted),
  // « En cours » (accent, with a beating mark). The core says the state; the
  // badge only names it. The mockup beats the word itself down to 35 %
  // opacity, below 4.5:1: here a mark beats and the word keeps its contrast.
  // `still` keeps the mark from pulsing where the journey's rules ask for it
  // (project 08, JAR-268).
  import { texts, type BadgeState } from "../texts";

  let { state, still = false }: { state: BadgeState; still?: boolean } = $props();
</script>

<span class="badge {state}" class:still>{texts.badge[state]}</span>

<style>
  .badge {
    font-size: var(--text-caption);
    font-weight: var(--weight-medium);
    white-space: nowrap;
  }

  .active,
  .ready {
    color: var(--color-success);
  }

  .waiting {
    color: var(--color-text-muted);
    font-weight: var(--weight-regular);
  }

  .error {
    color: var(--color-danger);
  }

  .working {
    display: inline-flex;
    align-items: center;
    gap: var(--space-6);
    color: var(--color-accent);
  }

  .working::before {
    content: "";
    width: var(--space-6);
    height: var(--space-6);
    background: currentColor;
    animation: beat var(--duration-beat) var(--ease-pulse) infinite;
  }

  /* The journey's rules ask for no pulsing (project 08, JAR-268): the word
     alone names the state, the mark stays a still square. */
  .working.still::before {
    animation: none;
  }

  @keyframes beat {
    50% {
      opacity: 0.35;
    }
  }
</style>
