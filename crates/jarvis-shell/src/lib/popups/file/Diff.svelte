<script lang="ts">
  // The diff of `PopupFichier`, line by line, in a fixed-width font: a
  // removed line on dark red, an added one on dark cyan, each with its
  // number and a sign (− or +) so color is not the only cue (WCAG 1.4.1);
  // a screen reader hears each line's kind. The lines come computed: the HUD
  // compares nothing. Once the change is undone, the diff turns back into
  // the file as it is: the added lines fold away, the removed ones lose
  // their mark (`undoProgress`, read from the HUD's clock).
  import { texts } from "../../texts";
  import type { DiffLine } from "../../protocol/DiffLine";
  import { lineFlash, lineNumber, undoProgress, type FileChangeStatus } from "./change";

  interface Props {
    lines: DiffLine[];
    status: FileChangeStatus;
    /** The HUD's clock, in ms. */
    nowMs: number;
    /** When the popup opened, on the same clock, for the lines' flash. */
    openedAtMs: number;
    reducedMotion: boolean;
  }

  let { lines, status, nowMs, openedAtMs, reducedMotion }: Props = $props();

  /** Once undone, the lines read as the file is now. */
  const undone = $derived(status.kind === "undone");
  const undo = $derived(undoProgress(status, nowMs, reducedMotion));

  const SIGNS = { kept: "", removed: "−", added: "+" } as const;
</script>

<div class="diff" role="group" aria-label={texts.popups.file.diff} style:--undo={undo}>
  {#each lines as line, index (index)}
    {@const flash = lineFlash(index, nowMs - openedAtMs, reducedMotion)}
    {@const gone = undone && line.kind === "added"}
    {@const number = lineNumber(line, undone)}
    <div
      class="line {line.kind}"
      aria-hidden={gone}
      style:opacity={flash.opacity * (line.kind === "added" ? 1 - undo : 1)}
      style:filter={flash.brightness === 1 ? undefined : `brightness(${flash.brightness})`}
    >
      <span class="number">{number}</span>
      <span class="sign" aria-hidden="true">{SIGNS[line.kind]}</span>
      <span class="text"
        ><span class="visually-hidden"
          >{texts.popups.file.line(number)}, {undone ? texts.popups.file.kinds.kept : texts.popups.file.kinds[line.kind]} :
        </span>{line.text}</span
      >
    </div>
  {/each}
</div>

<style>
  .diff {
    --row: 26px;
    padding: var(--space-8) 0;
    overflow: hidden;
    border: var(--stroke-hairline) solid var(--color-line-faint);
    border-radius: var(--radius);
    background: var(--color-surface-raised);
  }

  .line {
    display: grid;
    grid-template-columns: 34px 14px minmax(0, 1fr);
    box-sizing: border-box;
    height: var(--row);
    padding: 2px var(--space-14);
    overflow: hidden;
    font-family: var(--font-mono);
    font-size: var(--text-caption);
    line-height: calc(var(--row) - 4px);
    white-space: pre;
    color: var(--color-text-muted);
  }

  .text {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* Once undone, a removed line is the file's line again: its mark fades. */
  .removed {
    background: color-mix(in srgb, var(--color-diff-removed) calc((1 - var(--undo)) * 100%), transparent);
    color: color-mix(in srgb, var(--color-diff-removed-text) calc((1 - var(--undo)) * 100%), var(--color-text-muted));
  }

  .removed .sign {
    opacity: calc(1 - var(--undo));
  }

  /* Once undone, an added line folds away. */
  .added {
    height: calc(var(--row) * (1 - var(--undo)));
    padding-block: calc(2px * (1 - var(--undo)));
    background: var(--color-diff-added);
    color: var(--color-diff-added-text);
  }
</style>
