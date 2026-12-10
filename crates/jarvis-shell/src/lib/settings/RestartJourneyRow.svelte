<script lang="ts">
  // « Relancer l'accueil » (JAR-269, ADR-0072 point 6): `onboarding.restart`
  // only. The core opens the journey again and publishes `onboarding.state`;
  // the main window follows it. Nothing is written and the models already
  // installed stay, so the relaunch is held in memory until it ends.
  import type { Send } from "../bridge/send";
  import type { CommandError } from "../protocol/CommandError";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";

  let { send }: { send: Send } = $props();

  /** A `onboarding.restart` on its way; one at a time. */
  let busy = $state(false);
  /** Why the welcome could not be reopened, for the user. */
  let problem = $state<string | null>(null);

  /** Why `onboarding.restart` was refused, for the user. */
  function refusal(error: CommandError): string {
    return error.code === "onboarding_refused"
      ? texts.functions.restart.refused
      : texts.functions.restart.other(error.code);
  }

  async function restart(): Promise<void> {
    if (busy) return;
    busy = true;
    problem = null;
    try {
      const outcome = await send({ type: "onboarding.restart" });
      if (outcome.status === "rejected") problem = refusal(outcome.error);
    } catch {
      problem = texts.functions.restart.unreachable;
    } finally {
      busy = false;
    }
  }
</script>

<div class="row restart">
  <div class="text">
    <p class="label">{texts.functions.restart.title}</p>
    <p class="description">{texts.functions.restart.help}</p>
    <p class="status problem" role="status">{problem ?? ""}</p>
  </div>
  <div class="action">
    <Button aria-disabled={busy} onclick={() => void restart()}>
      {busy ? texts.functions.restart.opening : texts.functions.restart.action}
    </Button>
  </div>
</div>

<style>
  /* The mockup's row, with a button where the others put their switch. */
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--space-24);
    align-items: start;
    padding: var(--space-16) 0;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .row:last-child {
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  p {
    margin: 0;
  }

  .label {
    font-size: var(--text-heading);
    font-weight: var(--weight-semibold);
  }

  .description {
    margin: var(--space-6) 0 0;
    font-size: var(--text-body);
    line-height: 1.5;
    color: var(--color-text-soft);
  }

  .status {
    margin-top: var(--space-6);
    font-size: var(--text-small);
  }

  .problem {
    color: var(--color-danger);
  }

  .action {
    padding-top: var(--space-2);
  }
</style>
