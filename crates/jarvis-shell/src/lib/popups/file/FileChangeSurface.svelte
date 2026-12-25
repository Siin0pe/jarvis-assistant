<script lang="ts">
  // The changed-file popup a plugin shows:
  // the file, where and when, the diff the plugin computed, and the actions
  // it offers as its tools. The HUD compares nothing and runs nothing
  // itself: « Annuler la modification » is the plugin's tool, sent as any
  // other call.
  import { texts } from "../../texts";
  import type { FileChangePopup } from "../../protocol/FileChangePopup";
  import type { PluginId } from "../../protocol/PluginId";
  import type { Send } from "../../bridge/send";
  import PopupFrame from "../PopupFrame.svelte";
  import PopupActions from "../PopupActions.svelte";
  import type { FrameMotion } from "../motion";
  import Diff from "./Diff.svelte";
  import { sinceText } from "./change";
  import { fileChangeOf, fileStatusOf } from "../surface";

  interface Props {
    popup: FileChangePopup;
    pluginId: PluginId;
    send: Send;
    motion: FrameMotion;
    /** The HUD's clock, in ms. */
    nowMs: number;
    /** The calendar's time, in ms since the epoch, as `changedAtMs`. */
    calendarMs: number;
    /** When the popup was shown, on the same clock. */
    shownAtMs: number;
    reducedMotion: boolean;
    privacy: string | null;
    onclose: () => void;
  }

  let { popup, pluginId, send, motion, nowMs, calendarMs, shownAtMs, reducedMotion, privacy, onclose }: Props = $props();

  const change = $derived(fileChangeOf(popup));
  const status = $derived(fileStatusOf(popup, shownAtMs));
  const undone = $derived(status.kind === "undone");
</script>

<PopupFrame
  placement="orb"
  width={520}
  title={texts.popups.file.title(change.file)}
  subtitle={texts.popups.file.subtitle(change.folder, sinceText(change.changedAtMs, calendarMs))}
  {privacy}
  {motion}
  {onclose}
>
  <Diff lines={change.lines} {status} {nowMs} openedAtMs={shownAtMs} {reducedMotion} />
  <p class="undone" role="status">{undone ? texts.popups.file.undone : ""}</p>
  <div class="actions-wrap">
    <PopupActions actions={popup.actions} {pluginId} {send} />
  </div>
</PopupFrame>

<style>
  .undone {
    margin: var(--space-14) 0 0;
    font-size: var(--text-small);
    color: var(--color-success);
  }

  /* Nothing to say yet: the status line takes no room, and stays in the page to be heard when it speaks. */
  .undone:empty {
    margin: 0;
  }

  .actions-wrap {
    margin-top: var(--space-14);
  }
</style>
