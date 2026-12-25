<script lang="ts">
  // The journey's download step (ADR-0072): the models' progress inside the
  // frame, drawn by `ModelProgress` with its rows, pause, resume and
  // failed-row retry. The frame's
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
