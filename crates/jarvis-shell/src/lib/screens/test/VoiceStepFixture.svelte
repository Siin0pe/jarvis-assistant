<script lang="ts">
  // The « Langue et voix » step with props a test moves, as the core's
  // `settings.changed` and `models.state` would after the mount.
  import type { Send } from "../../bridge/send";
  import type { CoreSettings } from "../../protocol/CoreSettings";
  import type { ModelInstall } from "../../protocol/ModelInstall";
  import VoiceStep from "../steps/VoiceStep.svelte";

  let {
    settings,
    install = null,
    send,
  }: {
    settings: CoreSettings | null;
    install?: ModelInstall | null;
    send?: Send;
  } = $props();
  // The props are the state to start from; `show…` moves them, as the core would.
  // svelte-ignore state_referenced_locally (the first value alone is meant)
  let shownSettings = $state(settings);
  // svelte-ignore state_referenced_locally (the first value alone is meant)
  let shownInstall = $state(install);

  /** Shows the settings the core published. */
  export function showSettings(next: CoreSettings | null): void {
    shownSettings = next;
  }

  /** Shows the models' installation the core published. */
  export function showInstall(next: ModelInstall | null): void {
    shownInstall = next;
  }
</script>

<VoiceStep settings={shownSettings} install={shownInstall} {send} />
