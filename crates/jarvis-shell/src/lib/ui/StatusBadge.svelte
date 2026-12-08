<script lang="ts">
  // A status word: « Actif », « Prêt » (success), « En attente » (muted),
  // « En cours » (accent, with a beating mark). The core says the state; the
  // badge only names it. The mockup beats the word itself down to 35 %
  // opacity, below 4.5:1: here a mark beats and the word keeps its contrast.
  import { texts, type BadgeState } from "../texts";

  let { state }: { state: BadgeState } = $props();
</script>

<span class="badge {state}">{texts.badge[state]}</span>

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

  @keyframes beat {
    50% {
      opacity: 0.35;
    }
  }
</style>
