<script lang="ts">
  // `?demo=settings[&t=<ms>]`: the settings' « Modèle et voix » section
  // while the `profile_switch` stream of `jarvis-protocol` replays a switch
  // from the standard profile to the light one; commands are answered by
  // `demoSend`. `?demo=settings_missing` opens « Fonctions » with a core
  // that lists none, `?demo=settings_theme` the light theme;
  // `?demo=settings_voice` replays `voice_settings`, the voice column's
  // settings changing. `?demo=settings_listening` opens « Écoute et
  // mémoire » at rest, `?demo=settings_listening_wayland` with the shortcuts
  // the session cannot have. A `display` answers these settings of « Affichage ».
  // A `stream` replays another fixture, and
  // the commands in `without` are refused as a core without their service
  // refuses them; `answer` answers a command no fixture scripts. Dev only.
  import { onDestroy } from "svelte";
  import type { Send } from "../bridge/send";
  import type { Clock } from "../clock";
  import type { SettingsSection } from "../nav/screen";
  import type { Command } from "../protocol/Command";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { DisplaySettings } from "../protocol/DisplaySettings";
  import { HudStore } from "../stores/hud.svelte";
  import MainWindow from "../windows/MainWindow.svelte";
  import type { WindowSwitch } from "../windows/switch";
  import { demoSend, refuseAll } from "./outcomes";
  import { parseDemoParams } from "./params";
  import { startDemo } from "./start";

  let {
    section = "model",
    stream = "profile_switch",
    without = [],
    scrollTo = null,
    answer,
    display = null,
  }: {
    section?: SettingsSection;
    stream?: string;
    without?: Command["type"][];
    /**
     * A selector of a row to bring into view once the settings are drawn
     * (`settings_restart`): the capture bench cannot scroll.
     */
    scrollTo?: string | null;
    answer?: (command: Command, store: HudStore) => CommandOutcome | Promise<CommandOutcome> | null;
    /** The settings « Affichage » the core holds; the fixture's without. */
    display?: DisplaySettings | null;
  } = $props();

  let store: HudStore | null = $state(null);

  const send: Send = async (command) => {
    if (without.includes(command.type)) return refuseAll(command);
    const own = store === null ? null : (answer?.(command, store) ?? null);
    if (own !== null) return own;
    const outcome = await demoSend(command);
    if (display === null || outcome.status !== "settings") return outcome;
    return { ...outcome, settings: { ...outcome.settings, display } };
  };
  let stop = () => {};

  // The mockup's Tuesday, 1 December 2026, 09:42: the memory's dates depend
  // on the day the screen opened, never on the machine running the capture.
  const MOCKUP_TIME = new Date(2026, 11, 1, 9, 42).getTime();
  const clock: Clock = { now: () => MOCKUP_TIME };

  // The orb is not part of this demo: the settings never reduce.
  const windows: WindowSwitch = { reduce: async () => {}, restore: async () => {}, reduced: async () => false };

  void (async () => {
    const params = parseDemoParams(location.search);
    if (params === null) return;
    const started = await startDemo({ ...params, name: stream });
    if (started.kind !== "replay") return;
    stop = started.stop;
    const { settings } = started.store.state;
    if (display !== null && settings !== null) started.store.state.settings = { ...settings, display };
    // `&theme=light`: the theme's own switch shows what the screen wears.
    if (new URLSearchParams(location.search).get("theme") === "light") {
      started.store.state.theme = { pluginId: null, appearance: "light" };
    }
    store = started.store;
  })();

  onDestroy(() => stop());

  // The row a demo asks for, once the page has drawn it. The
  // section's rows load after the store (the plugins' list), so the row
  // moves down as they arrive: the loop scrolls again until it stays in
  // view, and gives up after 2 s.
  $effect(() => {
    if (store === null || scrollTo === null) return;
    const selector = scrollTo;
    let tries = 0;
    const timer = setInterval(() => {
      tries += 1;
      const row = document.querySelector(selector);
      const box = row?.closest("main") ?? null;
      if (row !== null && box !== null) {
        if (!inside(row, box)) row.scrollIntoView({ block: "end" });
        else {
          clearInterval(timer);
          return;
        }
      }
      if (tries >= 40) clearInterval(timer);
    }, 50);
    return () => clearInterval(timer);
  });

  /** Whether `row` lies wholly in the visible part of `box`. */
  function inside(row: Element, box: Element): boolean {
    const area = box.getBoundingClientRect();
    const place = row.getBoundingClientRect();
    return place.top >= area.top && place.bottom <= area.bottom;
  }
</script>

{#if store !== null}
  <MainWindow hud={store.state} {send} {windows} {clock} screen={{ name: "settings", section }} />
{/if}
