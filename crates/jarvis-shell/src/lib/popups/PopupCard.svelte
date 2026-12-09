<script lang="ts">
  // One popup a plugin showed (JAR-22): its frame's motion, the privacy note
  // in the HUD's words, and the surface's typed data. Nothing here reads
  // demo data or renders HTML; every button is the plugin's tool, and the
  // close asks the core (`popup.close`).
  import type { Send } from "../bridge/send";
  import { texts } from "../texts";
  import type { PopupView } from "../stores/hud";
  import FileChangeSurface from "./file/FileChangeSurface.svelte";
  import MailTemplateSurface from "./mail/MailTemplateSurface.svelte";
  import { frameMotion } from "./motion";
  import OfficeSurface from "./office/OfficeSurface.svelte";
  import ScreenLookSurface from "./screen/ScreenLookSurface.svelte";
  import { webAnswerOf } from "./surface";
  import WebSearchPopup from "./web/WebSearchPopup.svelte";

  interface Props {
    view: PopupView;
    /** The HUD's clock, in ms. */
    nowMs: number;
    /** The system's preference or the core's setting (ENF-07). */
    reducedMotion: boolean;
    send: Send;
    onclose: (id: string) => void;
  }

  let { view, nowMs, reducedMotion, send, onclose }: Props = $props();

  const motion = $derived(
    frameMotion({ openedAtMs: view.shownAtMs, closedAtMs: view.closedAtMs }, nowMs, reducedMotion),
  );
  const elapsedMs = $derived(nowMs - view.shownAtMs);
  const privacy = $derived(texts.popups.privacy[view.privacy]);
  const close = () => onclose(view.id);

  const surface = $derived(view.surface);
</script>

{#if motion.present}
  {#if surface.kind === "sources"}
    <WebSearchPopup
      data={webAnswerOf(surface)}
      {motion}
      {elapsedMs}
      {reducedMotion}
      {privacy}
      onclose={close}
    />
  {:else if surface.kind === "screen_look"}
    <ScreenLookSurface
      mode={surface.mode}
      area={surface.area}
      exchange={surface.exchange}
      {motion}
      {nowMs}
      shownAtMs={view.shownAtMs}
      {reducedMotion}
      {privacy}
      onclose={close}
    />
  {:else if surface.kind === "file_change"}
    <FileChangeSurface
      popup={surface}
      pluginId={view.pluginId}
      {send}
      {motion}
      {nowMs}
      shownAtMs={view.shownAtMs}
      {reducedMotion}
      {privacy}
      onclose={close}
    />
  {:else if surface.kind === "mail_template"}
    <MailTemplateSurface popup={surface} pluginId={view.pluginId} {send} {motion} {privacy} onclose={close} />
  {:else}
    <OfficeSurface
      popup={surface}
      pluginId={view.pluginId}
      {send}
      {motion}
      {nowMs}
      shownAtMs={view.shownAtMs}
      {reducedMotion}
      {privacy}
      onclose={close}
    />
  {/if}
{/if}
