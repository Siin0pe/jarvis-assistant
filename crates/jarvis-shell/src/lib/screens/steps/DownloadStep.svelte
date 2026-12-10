<script lang="ts">
  // The journey's sixth step (JAR-268, ADR-0072): the progress screen of the
  // first launch (JAR-158) inside the frame. It draws the same
  // `ModelProgress` block as `Onboarding.svelte`, so the rows, the pause, the
  // resume and a failed row's retry cannot drift from that screen; the frame's
  // « Suivant » waits for `models.state`'s `ready`, and the core verifies each
  // file by its SHA-256 before reporting it (ADR-0047).
  import type { Send } from "../../bridge/send";
  import type { ModelInstall } from "../../protocol/ModelInstall";
  import ModelProgress from "../ModelProgress.svelte";

  let {
    install = null,
    send,
    reducedMotion = false,
  }: {
    /** The installation last published (`models.state`), `null` before the core reports. */
    install?: ModelInstall | null;
    /** Sends the step's commands to the core. */
    send: Send;
    /** The core's `reducedMotion` setting; the system's is read too. */
    reducedMotion?: boolean;
  } = $props();
</script>

<ModelProgress {install} {send} {reducedMotion} />
