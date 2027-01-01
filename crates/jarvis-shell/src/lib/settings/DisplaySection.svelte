<script lang="ts">
  // « Affichage »: how the main window takes the screen, the screen it is
  // on, and its resolution or its size as the mode asks. A change applies at
  // once. Then the footer's measurements, the side of the functions' icons and
  // the minimal view, then a switch for each source of
  // the lines under the clock (`plugin.list`, `connection.list`). The screens
  // come from the shell (`display.screens`), read again when the window gets
  // the focus back, as one may have been plugged in; a system that places the
  // windows itself (Wayland) offers no screen.
  import type { Send } from "../bridge/send";
  import type { ConnectionInfo } from "../protocol/ConnectionInfo";
  import type { DisplayMode } from "../protocol/DisplayMode";
  import type { PluginInfo } from "../protocol/PluginInfo";
  import type { HudState } from "../stores/hud";
  import { texts } from "../texts";
  import CoreSwitch from "../ui/CoreSwitch.svelte";
  import Row from "../ui/Row.svelte";
  import type { SelectOption } from "../ui/Select.svelte";
  import DisplayRow from "./DisplayRow.svelte";
  import FunctionBarRow from "./FunctionBarRow.svelte";
  import { homeLineSources, withLineShown } from "./home-lines";
  import {
    DisplayChoice,
    FOLLOWS,
    screenOptions,
    screenValue,
    type Screens,
    sizeLabel,
    sizeOf,
    sizeOptions,
    sizeValue,
  } from "./display.svelte";

  let { hud, send }: { hud: HudState; send: Send } = $props();

  const words = texts.display;
  const titleId = $props.id();
  const MODES: readonly DisplayMode[] = ["fullscreen", "borderless", "windowed"];
  const modes: SelectOption<DisplayMode>[] = $derived(MODES.map((mode) => ({ value: mode, label: words.mode.names[mode] })));

  // The section stays mounted on one core: `send` never changes.
  // svelte-ignore state_referenced_locally (the first value alone is meant)
  const choice = new DisplayChoice(send, () => hud.settings);
  let known = $state<Screens | null>(null);
  let unread = $state(false);
  let listedPlugins = $state<PluginInfo[]>([]);
  let listedConnections = $state<ConnectionInfo[]>([]);
  const sources = $derived(
    homeLineSources(listedPlugins, listedConnections, hud.plugins, hud.settings?.language ?? "fr"),
  );

  const shown = $derived(choice.shown);
  const mode = $derived(shown?.mode ?? "fullscreen");
  const screen = $derived(known?.screens.find((s) => s.current) ?? null);
  const missing = $derived(
    shown !== null && shown.screen !== null && known?.screens.every((s) => s.id !== shown.screen) === true,
  );
  const screenHelp = $derived.by(() => {
    if (missing) return words.screen.missingHelp;
    return known?.screens.length === 1 ? words.screen.alone : undefined;
  });

  async function readScreens(): Promise<void> {
    try {
      const outcome = await send({ type: "display.screens" });
      if (outcome.status === "screens") known = { screens: outcome.screens, placeable: outcome.placeable };
    } catch (e: unknown) {
      console.warn("the screens could not be read", e);
    }
    unread = known === null;
  }

  /** Another screen offers other sizes: they are read again with it. */
  async function chooseScreen(value: string): Promise<void> {
    await choice.choose("screen", { screen: value === FOLLOWS ? null : value });
    await readScreens();
  }

  async function readSources(): Promise<void> {
    try {
      const outcome = await send({ type: "plugin.list" });
      if (outcome.status === "plugins") listedPlugins = outcome.plugins;
    } catch (e: unknown) {
      console.warn("the plugins could not be read", e);
    }
    try {
      const outcome = await send({ type: "connection.list" });
      if (outcome.status === "connections") listedConnections = outcome.connections;
    } catch (e: unknown) {
      console.warn("the connections could not be read", e);
    }
  }

  void choice.load();
  void readScreens();
  void readSources();
</script>

<svelte:window onfocus={() => void readScreens()} />

<div class="rows">
  <DisplayRow
    {choice}
    field="mode"
    label={words.mode.title}
    help={shown === null ? (choice.failed ? words.unknown : undefined) : words.mode.help[mode]}
    options={modes}
    selected={mode}
    onchoose={(value) => choice.choose("mode", { mode: value })}
  />
  {#if known !== null && shown !== null && screen !== null}
    {#if known.placeable}
      <DisplayRow
        {choice}
        field="screen"
        label={words.screen.title}
        help={screenHelp}
        options={screenOptions(known.screens, shown.screen)}
        selected={screenValue(known.screens, shown.screen)}
        onchoose={chooseScreen}
      />
    {/if}
    {#if mode === "windowed"}
      <DisplayRow
        {choice}
        field="windowSize"
        label={words.windowSize.title}
        help={words.windowSize.help}
        options={sizeOptions(words.windowSize.own, screen.windowSizes, shown.windowSize)}
        selected={sizeValue(shown.windowSize)}
        onchoose={(value) => choice.choose("windowSize", { windowSize: sizeOf(value) })}
      />
    {:else}
      <DisplayRow
        {choice}
        field="resolution"
        label={words.resolution.title}
        help={words.resolution.help}
        options={sizeOptions(words.resolution.own(sizeLabel(screen.size)), screen.resolutions, shown.resolution)}
        selected={sizeValue(shown.resolution)}
        onchoose={(value) => choice.choose("resolution", { resolution: sizeOf(value) })}
      />
    {/if}
  {/if}
  {#if shown !== null}
    <Row
      title={words.telemetry.title}
      status={choice.problem?.field === "showTelemetry" ? choice.problem.text : null}
      problem
    >
      {#snippet control(id, helpId)}
        <CoreSwitch
          {id}
          aria-describedby={helpId}
          checked={choice.settings?.showTelemetry === true}
          onchange={(on) => void choice.place("showTelemetry", { showTelemetry: on })}
        />
      {/snippet}
    </Row>
    <FunctionBarRow {choice} />
    <Row
      title={words.minimalView.title}
      help={words.minimalView.help}
      status={choice.problem?.field === "minimalView" ? choice.problem.text : null}
      problem
    >
      {#snippet control(id, helpId)}
        <CoreSwitch
          {id}
          aria-describedby={helpId}
          checked={shown.minimalView}
          onchange={(on) => void choice.choose("minimalView", { minimalView: on })}
        />
      {/snippet}
    </Row>
    <section class="home-lines" aria-labelledby="{titleId}">
      <h2 class="settings-sec text-body weight-semibold" id={titleId}>{words.homeLines.title}</h2>
      <p class="help text-body">{words.homeLines.help}</p>
      {#each sources as source (source.id)}
        <Row
          title={source.name}
          help={source.disabled ? words.homeLines.disabled : null}
          status={choice.problem?.field === `home:${source.id}` ? choice.problem.text : null}
          problem
        >
          {#snippet control(id, helpId)}
            <CoreSwitch
              {id}
              aria-describedby={helpId}
              checked={!shown.hiddenHomeLines.includes(source.id)}
              onchange={(on) =>
                void choice.choose(`home:${source.id}`, {
                  hiddenHomeLines: withLineShown(shown.hiddenHomeLines, source.id, on),
                })}
            />
          {/snippet}
        </Row>
      {/each}
    </section>
  {/if}
</div>
{#if unread}<p class="text-caption unread" role="status">{words.screensUnknown}</p>{/if}

<style>
  .rows {
    display: flex;
    flex-direction: column;
    margin-top: var(--space-16);
  }

  .home-lines {
    display: flex;
    flex-direction: column;
  }

  .help {
    margin: 0;
    color: var(--color-text-muted);
  }

  .unread {
    margin: var(--space-12) 0 0;
    color: var(--color-text-muted);
  }
</style>
