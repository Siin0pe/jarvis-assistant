<script lang="ts">
  // The Office changes surface (JAR-163, mockup `PopupOffice.dc.html`), the
  // content of a side `PopupFrame` beside Word: the numbered changes, which
  // come in one after another as the mockup writes them into the document,
  // then « Accepter tout », « Voir dans Word » and « Annuler ». The document
  // itself stays in Word.
  //
  // The actions are the plugin's (JAR-26): without them the buttons are off
  // and a line says so. A plugin's popup gives its own `actions` snippet
  // instead (JAR-22), the tools the surface declares. Each row's entry is a
  // pure function of the HUD's clock, so the capture bench steps it.
  import type { Snippet } from "svelte";
  import Button from "../../ui/Button.svelte";
  import { texts } from "../../texts";
  import { AT_REST, frameMotion } from "../motion";
  import { changeRowAtMs, officeAppNames, type OfficeChanges } from "./changes";

  interface Props {
    changes: OfficeChanges;
    /** When the card opened, on the HUD's clock. */
    openedAtMs: number;
    nowMs: number;
    reducedMotion: boolean;
    onaccept?: () => void;
    onshow?: () => void;
    oncancel?: () => void;
    /** The buttons a plugin's popup offers, instead of the three demo actions. */
    actions?: Snippet;
  }

  let { changes, openedAtMs, nowMs, reducedMotion, onaccept, onshow, oncancel, actions }: Props = $props();
  const t = texts.popups.office;
  const wired = $derived(onaccept !== undefined && onshow !== undefined && oncancel !== undefined);

  function row(index: number) {
    // Reduced motion lists them all as the card opens, as the mockup does.
    if (reducedMotion) return AT_REST;
    const at = openedAtMs + changeRowAtMs(index);
    return frameMotion({ openedAtMs: at, closedAtMs: null }, nowMs, reducedMotion);
  }
</script>

<ol aria-label={t.list}>
  {#each changes.changes as change, index (index)}
    {@const motion = row(index)}
    <li
      style:opacity={motion.present ? motion.opacity : 0}
      style:visibility={motion.present ? undefined : "hidden"}
      style:transform={motion.offsetPx === 0 ? undefined : `translateY(${motion.offsetPx}px)`}
    >
      <span class="number" aria-hidden="true">{index + 1}</span>
      <span>{change}</span>
    </li>
  {/each}
</ol>
<div class="actions">
  {#if actions !== undefined}
    {@render actions()}
  {:else}
    <Button variant="primary" disabled={!wired} onclick={() => onaccept?.()}>{t.acceptAll}</Button>
    <Button disabled={!wired} onclick={() => onshow?.()}>{t.showIn(officeAppNames[changes.app])}</Button>
    <Button variant="danger" disabled={!wired} onclick={() => oncancel?.()}>{t.cancel}</Button>
  {/if}
</div>
{#if actions === undefined && !wired}
  <p class="note">{t.actionsUnavailable}</p>
{/if}

<style>
  ol {
    margin: 0;
    padding: 0;
    list-style: none;
    border-bottom: var(--stroke-hairline) solid rgb(var(--color-accent-rgb) / 0.14);
  }

  li {
    display: grid;
    grid-template-columns: 18px minmax(0, 1fr);
    gap: var(--space-10);
    padding: var(--space-12) 0;
    border-top: var(--stroke-hairline) solid rgb(var(--color-accent-rgb) / 0.14);
    font-size: var(--text-small);
    line-height: 1.45;
  }

  .number {
    color: var(--color-accent);
  }

  .actions {
    display: flex;
    gap: var(--space-8);
    margin-top: var(--space-16);
  }

  .actions > :global(*) {
    flex: 1;
  }

  .note {
    margin: var(--space-8) 0 0;
    font-size: var(--text-caption);
    color: var(--color-text-muted);
  }
</style>
