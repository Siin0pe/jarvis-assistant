<script lang="ts">
  // A status word: « Actif », « Prêt » (success), « En attente » (muted),
  // « En cours » (accent, after a square mark). The core says the state; the
  // badge only names it.
  import { texts, type BadgeState } from "../texts";

  let { badge }: { badge: BadgeState } = $props();
</script>

<span class="badge {badge}">{texts.badge[badge]}</span>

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
  }
</style>
