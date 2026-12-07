<script lang="ts">
  // « Fichier modifié » (`PopupFichier`, JAR-162): which file Jarvis
  // changed, where and when, the diff, « Annuler la modification » and
  // « Ouvrir le fichier », in a card above the orb. The owner holds what the
  // files plugin reports (JAR-23 will) and runs the actions: an undo is the
  // plugin's tool, announced and checked as any call (JAR-169's proposal).
  import PopupFrame from "../PopupFrame.svelte";
  import type { FrameMotion } from "../motion";
  import { texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import Diff from "./Diff.svelte";
  import { sinceText, undoProgress, type FileChange, type FileChangeStatus } from "./change";

  interface Props {
    change: FileChange;
    status: FileChangeStatus;
    motion: FrameMotion;
    /** The HUD's clock, in ms. */
    nowMs: number;
    /** When the popup opened, on the same clock. */
    openedAtMs: number;
    reducedMotion: boolean;
    onundo: () => void;
    onopen: () => void;
    onclose: () => void;
  }

  let { change, status, motion, nowMs, openedAtMs, reducedMotion, onundo, onopen, onclose }: Props = $props();

  const undone = $derived(status.kind === "undone");
  const undoing = $derived(status.kind === "undoing");

  let actions: HTMLDivElement | undefined = $state();

  // The undo button goes once the change is undone: a focus it held, now
  // lost to the page, moves to « Ouvrir le fichier », the action left.
  $effect(() => {
    if (!undone || actions === undefined) return;
    const active = document.activeElement;
    if (active === null || active === document.body) actions.querySelector("button")?.focus({ preventScroll: true });
  });
</script>

<PopupFrame
  placement="orb"
  width={520}
  title={texts.popups.file.title(change.file)}
  subtitle={texts.popups.file.subtitle(change.folder, sinceText(change.changedAtMs, nowMs))}
  privacy={texts.popups.file.privacy}
  {motion}
  {onclose}
>
  <Diff
    lines={change.lines}
    elapsedMs={nowMs - openedAtMs}
    undo={undoProgress(status, nowMs, reducedMotion)}
    {undone}
    {reducedMotion}
  />
  <p class="undone" role="status">{undone ? texts.popups.file.undone(change.file) : ""}</p>
  <div class="actions" bind:this={actions}>
    {#if !undone}
      <!-- `aria-disabled` while the plugin restores the file: the button keeps the focus. -->
      <Button
        variant="primary"
        aria-disabled={undoing}
        onclick={() => {
          if (!undoing) onundo();
        }}
      >
        {undoing ? texts.popups.file.undoing : texts.popups.file.undo}
      </Button>
    {/if}
    <Button onclick={onopen}>{texts.popups.file.open}</Button>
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

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8);
    margin-top: var(--space-14);
  }
</style>
