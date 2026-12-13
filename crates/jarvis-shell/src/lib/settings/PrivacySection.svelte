<script lang="ts">
  // « Confidentialité »: the screens that erase memories and conversations,
  // and Jarvis's folders opened in the system's file manager (`folder.open`).
  import type { Send } from "../bridge/send";
  import type { Navigator } from "../nav/navigator.svelte";
  import type { JarvisFolder } from "../protocol/JarvisFolder";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";

  let { send, nav }: { send: Send; nav: Navigator } = $props();

  const id = $props.id();

  let folderFailed = $state(false);

  async function open(folder: JarvisFolder): Promise<void> {
    folderFailed = false;
    let accepted = false;
    try {
      accepted = (await send({ type: "folder.open", folder })).status === "accepted";
    } catch {
      accepted = false;
    }
    folderFailed = !accepted;
  }
</script>

<div class="page">
  <section aria-labelledby="{id}-erase">
    <h2 id="{id}-erase" class="text-title">{texts.privacy.eraseTitle}</h2>
    <ul>
      <li class="row">
        <span id="{id}-memories">{texts.privacy.memories}</span>
        <Button size="compact" aria-describedby="{id}-memories" onclick={() => nav.open({ name: "settings", section: "listening" })}>
          {texts.privacy.open}
        </Button>
      </li>
      <li class="row">
        <span id="{id}-conversations">{texts.privacy.conversations}</span>
        <Button size="compact" aria-describedby="{id}-conversations" onclick={() => nav.open({ name: "history" })}>
          {texts.privacy.open}
        </Button>
      </li>
    </ul>
  </section>

  <section aria-labelledby="{id}-folders">
    <h2 id="{id}-folders" class="text-title">{texts.privacy.foldersTitle}</h2>
    <ul>
      <li class="row">
        <span id="{id}-data">{texts.privacy.dataFolder}</span>
        <Button size="compact" aria-describedby="{id}-data" onclick={() => void open("data")}>{texts.privacy.open}</Button>
      </li>
      <li class="row">
        <span id="{id}-logs">{texts.privacy.logs}</span>
        <Button size="compact" aria-describedby="{id}-logs" onclick={() => void open("logs")}>{texts.privacy.open}</Button>
      </li>
    </ul>
    {#if folderFailed}
      <p class="problem" role="alert">{texts.privacy.openFailed}</p>
    {/if}
  </section>
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--space-32);
    max-width: 560px;
  }

  h2 {
    margin: 0;
  }

  ul {
    list-style: none;
    margin: var(--space-14) 0 0;
    padding: 0;
  }

  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--space-16);
    align-items: center;
    padding: var(--space-10) 0;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
    font-size: var(--text-body);
  }

  .row:last-child {
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .problem {
    margin: var(--space-14) 0 0;
    font-size: var(--text-small);
    color: var(--color-danger);
  }
</style>
