<script lang="ts">
  // The Office changes a plugin shows (JAR-22, the content of JAR-163): the
  // document's changes in a side card, the render of the slide it added and
  // its check under it, and the plugin's own button to open the document.
  // The document itself stays in Word, Excel or PowerPoint.
  import type { Send } from "../../bridge/send";
  import type { OfficeChangesPopup } from "../../protocol/OfficeChangesPopup";
  import type { PluginId } from "../../protocol/PluginId";
  import { texts } from "../../texts";
  import PopupActions from "../PopupActions.svelte";
  import PopupFrame from "../PopupFrame.svelte";
  import type { FrameMotion } from "../motion";
  import { officeChangesOf, slideOf } from "../surface";
  import ChangeList from "./ChangeList.svelte";
  import SlideCheck from "./SlideCheck.svelte";

  interface Props {
    popup: OfficeChangesPopup;
    pluginId: PluginId;
    send: Send;
    motion: FrameMotion;
    /** The HUD's clock, in ms. */
    nowMs: number;
    /** When the popup was shown, on the same clock. */
    shownAtMs: number;
    reducedMotion: boolean;
    privacy: string | null;
    onclose: () => void;
  }

  let { popup, pluginId, send, motion, nowMs, shownAtMs, reducedMotion, privacy, onclose }: Props = $props();

  const t = texts.popups.office;
  const changes = $derived(officeChangesOf(popup));
  const slide = $derived(slideOf(popup));

  /** The gap between the two cards, as the mockup stacks them. */
  const GAP_PX = 16;
  let changesCard: HTMLElement | undefined = $state();
  let slideTop = $state(470);
  $effect(() => {
    const dialog = changesCard?.querySelector("dialog");
    if (!dialog) return;
    const observer = new ResizeObserver(() => (slideTop = dialog.offsetTop + dialog.offsetHeight + GAP_PX));
    observer.observe(dialog);
    return () => observer.disconnect();
  });
</script>

{#snippet actions()}
  <PopupActions actions={popup.actions} {pluginId} {send} app={popup.app} />
{/snippet}

<div class="card" bind:this={changesCard}>
  <PopupFrame
    placement="side"
    width={448}
    eyebrow={t.eyebrow}
    title={t.changes(changes.changes.length, changes.document)}
    subtitle={t.tracked}
    {privacy}
    {motion}
    {onclose}
  >
    <ChangeList
      {changes}
      openedAtMs={shownAtMs}
      {nowMs}
      {reducedMotion}
      {actions}
    />
  </PopupFrame>
</div>

{#if slide !== null}
  <PopupFrame
    placement="side"
    width={448}
    top={slideTop}
    corners="two"
    eyebrow={t.rendered}
    title={t.slideAdded(slide.slide, changes.document)}
    {privacy}
    {motion}
    {onclose}
  >
    <SlideCheck {slide} />
  </PopupFrame>
{/if}

<style>
  /* Holds the first card only to measure it: the card itself is fixed. */
  .card {
    display: contents;
  }
</style>
