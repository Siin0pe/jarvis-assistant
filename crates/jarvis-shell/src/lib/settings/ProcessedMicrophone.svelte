<script lang="ts">
  // The line under a microphone whose noise suppressor reshapes the voice
  // (`AudioDevice.processed`), in the settings and in the journey's
  // microphone step: Jarvis hears it badly, and one click takes the direct
  // microphone. It never blocks: the choice stays the user's, and the line
  // goes once a direct microphone is in use.
  import type { AudioDevice } from "../protocol/AudioDevice";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import Message from "../ui/Message.svelte";
  import { processedMicrophone } from "./voice";

  let {
    devices,
    chosen,
    choose,
  }: {
    /** `audio.devices`'s answer, `null` until it comes or when it failed. */
    devices: readonly AudioDevice[] | null;
    /** The settings' `inputDevice`: `null` follows the system's default. */
    chosen: string | null;
    /** Sends the direct microphone's id as the new `inputDevice`. */
    choose: (id: string) => void;
  } = $props();

  const processed = $derived(processedMicrophone(devices, chosen));
</script>

{#if processed !== null}
  <div class="processed">
    <Message tone="wait" class="processed-line">{texts.voice.processed}</Message>
    {#if processed.direct !== null}
      {@const direct = processed.direct}
      <Button size="compact" onclick={() => choose(direct.id)}>{texts.voice.useDirect(direct.name)}</Button>
    {/if}
  </div>
{/if}

<style>
  .processed {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-8);
    margin-top: var(--space-12);
  }

  :global(.processed-line) {
    line-height: var(--leading-list);
  }

  .processed :global(button) {
    max-width: 100%;
    padding-block: var(--space-4);
    white-space: normal;
    overflow-wrap: anywhere;
  }
</style>
