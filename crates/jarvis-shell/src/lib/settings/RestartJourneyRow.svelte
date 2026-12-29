<script lang="ts">
  // « Relancer l'accueil » (ADR-0072 point 6): `onboarding.restart`
  // only. The core opens the journey again and publishes `onboarding.state`;
  // the main window follows it. Nothing is written and the models already
  // installed stay, so the relaunch is held in memory until it ends.
  import type { Send } from "../bridge/send";
  import type { CommandError } from "../protocol/CommandError";
  import { type Sentence, texts } from "../texts";
  import Button from "../ui/Button.svelte";

  let { send }: { send: Send } = $props();

  /** A `onboarding.restart` on its way; one at a time. */
  let busy = $state(false);
  /** Why the welcome could not be reopened, for the user. */
  let problem = $state<Sentence | null>(null);

  /** Why `onboarding.restart` was refused, for the user. */
  function refusal(error: CommandError): string {
    return error.code === "onboarding_refused"
      ? texts.general.restart.refused
      : texts.general.restart.other;
  }

  async function restart(): Promise<void> {
    if (busy) return;
    busy = true;
    problem = null;
    try {
      const outcome = await send({ type: "onboarding.restart" });
      if (outcome.status === "rejected") problem = () => refusal(outcome.error);
    } catch {
      problem = () => texts.general.restart.unreachable;
    } finally {
      busy = false;
    }
  }
</script>

<div class="row restart">
  <Button aria-disabled={busy} onclick={() => void restart()}>
    {busy ? texts.general.restart.opening : texts.general.restart.action}
  </Button>
  <p class="status problem" role="status">{problem?.() ?? ""}</p>
</div>

<style>
  /* The button alone on its row, where the others put a label and a switch. */
  .row {
    display: flex;
    align-items: center;
    gap: var(--space-16);
    padding: var(--space-16) 0;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .row:last-child {
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .status {
    margin: 0;
    font-size: var(--text-small);
  }

  .problem {
    color: var(--color-danger);
  }
</style>
