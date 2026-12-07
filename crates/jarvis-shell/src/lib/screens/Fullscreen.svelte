<script lang="ts">
  // The full screen's frame (JAR-136): the brand, « Réduire », the ways to
  // the settings and the history, and the keyboard hints. At the bottom, the
  // request and the answer word by word, the keyboard entry and « Arrêter »
  // (JAR-143). The approval card (JAR-147) waits at the bottom right, as
  // near the orb. The core and the panels fill it with JAR-145 and the
  // screens after it; until then it shows what it is given between its parts.
  import type { Snippet } from "svelte";
  import Approval from "../approval/Approval.svelte";
  import { send as coreSend, type Send } from "../bridge/send";
  import Answer from "../fullscreen/answer/Answer.svelte";
  import Composer from "../fullscreen/answer/Composer.svelte";
  import { currentKeySystem, keyHints } from "../fullscreen/keys";
  import type { Navigator } from "../nav/navigator.svelte";
  import { focusOnMount } from "../nav/focus";
  import { DEFAULT_SECTION } from "../nav/screen";
  import type { HudStore } from "../stores/hud.svelte";
  import { texts } from "../texts";

  let {
    nav,
    children,
    store = null,
    send,
    draft,
  }: {
    nav: Navigator;
    /** The core's state; `null` until the bridge feeds one (JAR-137). */
    store?: HudStore | null;
    /**
     * Sends the card's answer, and the keyboard entry's commands. The card
     * shows only when it is given (JAR-147); the entry uses the core's
     * `send` without it.
     */
    send?: Send;
    /** Opens the keyboard entry with this text (the demo's typing). */
    draft?: string;
    /** What the full screen shows between its frame's parts. */
    children?: Snippet;
  } = $props();

  const turn = $derived(store?.state.turn ?? null);
  const system = currentKeySystem();
  const hints = $derived(keyHints(store?.state.shortcuts ?? null, system));
</script>

<div class="fullscreen">
  <header>
    <div>
      <h1 class="text-brand" tabindex="-1" use:focusOnMount>{texts.brand.name}</h1>
      <p class="tagline text-caption">{texts.brand.tagline}</p>
    </div>
    <button type="button" class="reduce" onclick={() => nav.reduce()}>{texts.nav.reduce}</button>
  </header>

  {#if children !== undefined}
    <div class="content">{@render children()}</div>
  {/if}

  <div class="bottom">
    <nav class="shortcuts" aria-label="Jarvis">
      <button type="button" onclick={() => nav.open({ name: "settings", section: DEFAULT_SECTION })}>
        {texts.nav.settings}
      </button>
      <button type="button" onclick={() => nav.open({ name: "history" })}>{texts.nav.history}</button>
    </nav>
    {#if store !== null}
      <Answer {turn} clock={store.clock} />
    {/if}
  </div>

  {#if store !== null && send !== undefined}
    <div class="approval">
      <Approval {store} {send} />
    </div>
  {/if}

  <footer class="text-caption">
    <span></span>
    {#if store !== null}
      <!-- Typing waits for the bridge to show what it starts (JAR-137). -->
      <Composer {turn} send={send ?? coreSend} {draft} />
    {:else}
      <span></span>
    {/if}
    <span class="hints">{hints.join(texts.keys.separator)}</span>
  </footer>
</div>

<style>
  .fullscreen {
    position: relative;
    height: 100%;
    overflow: hidden;
    background: radial-gradient(
      circle at 50% 45%,
      var(--color-bg-glow-center),
      var(--color-bg-glow-mid) 45%,
      var(--color-bg) 80%
    );
  }

  header {
    position: absolute;
    left: var(--space-56);
    right: var(--space-56);
    top: var(--space-36);
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
  }

  h1 {
    margin: 0;
  }

  .tagline {
    margin: var(--space-4) 0 0;
  }

  button {
    font-family: var(--font-condensed);
    font-size: var(--text-small);
    color: var(--color-text);
    background: none;
    border: var(--stroke-hairline) solid var(--color-line-strong);
    cursor: pointer;
  }

  button:hover {
    border-color: var(--color-accent);
  }

  .reduce {
    min-height: var(--target-min);
    padding: var(--space-10) var(--space-16);
    clip-path: polygon(
      var(--chamfer-md) 0,
      100% 0,
      100% calc(100% - var(--chamfer-md)),
      calc(100% - var(--chamfer-md)) 100%,
      0 100%,
      0 var(--chamfer-md)
    );
  }

  .content {
    position: absolute;
    left: var(--space-56);
    right: var(--space-56);
    top: 140px;
    bottom: 232px;
    overflow: auto;
  }

  /* The mockup's column: the chips 232 px above the bottom (668 px of 900),
     whatever the window's height, so the answer never reaches the footer. */
  .bottom {
    position: absolute;
    left: max(var(--space-56), calc(50% - 420px));
    right: max(var(--space-56), calc(50% - 420px));
    top: calc(100% - 232px);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-12);
  }

  .shortcuts {
    display: flex;
    justify-content: center;
    gap: var(--space-10);
  }

  /* The mockup's chips, 34 px: a compact target, over WCAG 2.5.8's 24 px. */
  .shortcuts button {
    min-height: var(--target-compact);
    padding: var(--space-8) var(--space-14);
  }

  .approval {
    position: absolute;
    right: var(--space-40);
    bottom: 140px;
  }

  footer {
    position: absolute;
    left: var(--space-56);
    right: var(--space-56);
    bottom: var(--space-24);
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
    align-items: center;
    gap: var(--space-24);
  }

  /* Wraps on a narrow window rather than leave it. */
  .hints {
    justify-self: end;
    text-align: right;
  }
</style>
