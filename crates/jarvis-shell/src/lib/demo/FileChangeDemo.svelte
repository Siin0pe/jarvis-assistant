<script lang="ts">
  // `?demo=popup_file[&t=<ms>]`: « Fichier modifié » beside an editor
  // window, with `PopupFichier`'s data (JAR-162). Stopped at `&t=`, it
  // follows `FILE_TIMELINE`: the popup opens, its lines flash in,
  // « Annuler la modification » at 3 s, the file restored at 3.6 s, the
  // close at 5.6 s, so the bench draws it in one GIF. Running, the undo is
  // pressed by the user and the file comes back after the same wait. The
  // files plugin (JAR-23) will report the change and restore the file;
  // nothing here touches a file. Dev only.
  import { onDestroy } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import { linesSettledAfterMs, undoProgress, type FileChangeStatus } from "../popups/file/change";
  import FileChangePopup from "../popups/file/FileChangePopup.svelte";
  import { frameMotion, type PopupTimes } from "../popups/motion";
  import Button from "../ui/Button.svelte";
  import OrbWindow from "../windows/OrbWindow.svelte";
  import { parseDemoParams } from "./params";
  import { FILE_TIMELINE, FILE_UNDO_MS, fileSample } from "./popups";
  import { ReplayClock } from "./replay";
  import { DemoTicker } from "./ticker";

  const params = parseDemoParams(location.search);
  const frozen = params?.atMs != null;
  const clock = new ReplayClock(0, params?.atMs ?? null, params?.speed ?? 1);
  const reducedMotion = $derived(prefersReducedMotion.current);

  let now = $state(clock.now());
  let times: PopupTimes = $state({
    openedAtMs: FILE_TIMELINE.openAtMs,
    closedAtMs: frozen ? FILE_TIMELINE.closeAtMs : null,
  });
  let running: FileChangeStatus = $state({ kind: "applied" });
  let note = $state("");

  /** Stopped: the status the timeline gives; running: the one the plugin would report. */
  const status: FileChangeStatus = $derived.by(() => {
    if (!frozen) return running;
    if (now < FILE_TIMELINE.undoAtMs) return { kind: "applied" };
    if (now < FILE_TIMELINE.undoneAtMs) return { kind: "undoing" };
    return { kind: "undone", atMs: FILE_TIMELINE.undoneAtMs };
  });
  const motion = $derived(frameMotion(times, now, reducedMotion));
  const moving = $derived(
    motion.moving ||
      now - times.openedAtMs < linesSettledAfterMs(fileSample.lines.length, reducedMotion) ||
      (status.kind === "undone" && undoProgress(status, now, reducedMotion) < 1),
  );

  const ticker = new DemoTicker(
    clock,
    () => moving,
    (nowMs) => (now = nowMs),
  );
  let restore: ReturnType<typeof setTimeout> | null = null;

  function undo() {
    running = { kind: "undoing" };
    restore = setTimeout(() => {
      restore = null;
      running = { kind: "undone", atMs: clock.now() };
      ticker.run();
    }, FILE_UNDO_MS);
  }

  /** A restore still pending belongs to the popup that asked for it. */
  function forgetRestore() {
    if (restore !== null) clearTimeout(restore);
    restore = null;
  }

  function close() {
    if (times.closedAtMs !== null) return;
    forgetRestore();
    times = { ...times, closedAtMs: clock.now() };
    ticker.run();
  }

  function reopen() {
    forgetRestore();
    running = { kind: "applied" };
    note = "";
    times = { openedAtMs: clock.now(), closedAtMs: null };
    ticker.run();
  }

  ticker.run(FILE_TIMELINE.openAtMs);
  onDestroy(() => {
    ticker.stop();
    forgetRestore();
  });
</script>

<div class="desktop">
  <!-- The editor the file is open in, drawn as `PopupFichier` draws it. -->
  <div class="app" aria-hidden="true">
    <div class="app-bar"></div>
    <div class="app-body">
      <span style:width="58%"></span><span style:width="80%"></span><span style:width="44%"></span>
    </div>
  </div>

  {#if motion.present}
    <FileChangePopup
      change={fileSample}
      {status}
      {motion}
      nowMs={now}
      openedAtMs={times.openedAtMs}
      {reducedMotion}
      onundo={undo}
      onopen={() => (note = "L'ouverture du fichier arrive avec jarvis.files.")}
      onclose={close}
    />
  {:else if !frozen && times.closedAtMs !== null}
    <div class="reopen"><Button onclick={reopen}>Rouvrir</Button></div>
  {/if}
  <p class="note" role="status">{note}</p>

  <!-- The reduced window, its real size (`NavigationDemo`). -->
  <div class="orb-window">
    <OrbWindow onopen={() => {}} />
  </div>
</div>

<style>
  .desktop {
    position: fixed;
    inset: 0;
    overflow: hidden;
    background: var(--color-bg);
  }

  .app {
    position: absolute;
    top: 48px;
    left: 60px;
    width: 860px;
    height: 600px;
    border-radius: var(--radius);
    background: var(--color-surface-raised);
    box-shadow: 0 10px 30px rgb(0 0 0 / 0.08);
  }

  .app-bar {
    height: 38px;
    border-bottom: var(--stroke-hairline) solid #0c1c26;
  }

  .app-body {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 32px;
  }

  .app-body span {
    height: 10px;
    border-radius: var(--radius);
    background: #0c1c26;
  }

  .reopen {
    position: absolute;
    top: var(--space-24);
    left: var(--space-24);
  }

  .note {
    position: absolute;
    bottom: var(--space-24);
    left: var(--space-24);
    margin: 0;
    color: var(--color-text-muted);
  }

  .orb-window {
    position: absolute;
    right: 32px;
    bottom: 32px;
    width: 96px;
    height: 96px;
  }
</style>
