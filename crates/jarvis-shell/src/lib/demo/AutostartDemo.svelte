<script lang="ts">
  // `?demo=autostart_question&t=<ms>`: the first launch's question on the
  // full screen. `autostart_setting` is « Général » with the
  // switch off, turned on at `PRESS_MS`. As the capture bench steps a GIF,
  // each frame is a fresh page which plays the user's moves up to its `t`;
  // the answers are the ones `jarvis-protocol` wrote, over its `rest` stream.
  // Dev only.
  import { tick } from "svelte";
  import type { Send } from "../bridge/send";
  import ask from "../protocol/fixtures/outcomes/autostart.ask.json";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { HudStore } from "../stores/hud.svelte";
  import MainWindow from "../windows/MainWindow.svelte";
  import type { WindowSwitch } from "../windows/switch";
  import { demoSend } from "./outcomes";
  import { parseDemoParams } from "./params";
  import { startDemo } from "./start";

  const FOCUS_MS = 800;
  const PRESS_MS = 1600;

  const params = parseDemoParams(location.search);
  const setting = params?.name === "autostart_setting";
  // Not started with the computer until the user's move.
  const send: Send = (command) =>
    command.type === "autostart.get" ? Promise.resolve(ask as CommandOutcome) : demoSend(command);
  const windows: WindowSwitch = { reduce: async () => {}, restore: async () => {}, reduced: async () => false };

  let busy = $state(true);
  let store: HudStore | null = $state(null);
  let root: HTMLElement | undefined = $state();

  /** The control the user moves, once the page has read the core's answer. */
  async function control(): Promise<HTMLElement> {
    const label = setting ? "Lancer au démarrage" : "Oui, au démarrage";
    for (;;) {
      const found = setting
        ? [...(root?.querySelectorAll("label") ?? [])].find((l) => l.textContent === label)?.control
        : [...(root?.querySelectorAll("button") ?? [])].find((b) => b.textContent?.trim() === label);
      if (found && !found.matches(":disabled")) return found;
      await new Promise((resolve) => requestAnimationFrame(resolve));
    }
  }

  // The rows above load after the store and push the row down: scrolls again
  // until it stays in view, and gives up after 2 s.
  async function keepInView(row: Element): Promise<void> {
    const box = row.closest("main");
    if (box === null) return;
    for (let tries = 0; tries < 40; tries += 1) {
      await new Promise((resolve) => setTimeout(resolve, 50));
      const area = box.getBoundingClientRect();
      const place = row.getBoundingClientRect();
      if (place.top >= area.top && place.bottom <= area.bottom) return;
      row.scrollIntoView({ block: "end" });
    }
  }

  async function play(): Promise<void> {
    const at = params?.atMs ?? 0;
    const target = await control();
    if (setting) await keepInView(target.parentElement ?? target);
    if (at >= FOCUS_MS) target.focus({ focusVisible: true } as FocusOptions);
    if (at >= PRESS_MS) {
      target.click();
      // The question goes away, the switch moves: the demo core accepted.
      while (setting ? !(target as HTMLInputElement).checked : target.isConnected) {
        await new Promise((resolve) => requestAnimationFrame(resolve));
      }
    }
    await tick();
    busy = false;
  }

  void (async () => {
    if (params === null) return;
    const started = await startDemo({ ...params, name: "rest" });
    if (started.kind !== "replay") return;
    store = started.store;
    await play();
  })();
</script>

<div bind:this={root} aria-busy={busy} class="contents">
  {#if store !== null}
    <MainWindow {store} {send} {windows} screen={setting ? { name: "settings", section: "general" } : undefined} />
  {/if}
</div>

<style>
  /* Lays out nothing: the window fills the page as in every other demo. */
  .contents {
    display: contents;
  }
</style>
