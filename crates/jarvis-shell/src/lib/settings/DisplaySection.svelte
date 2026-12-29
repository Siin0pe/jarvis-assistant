<script lang="ts">
  // « Affichage »: how the main window takes the screen, the screen it is
  // on, and its resolution or its size as the mode asks. A change applies at
  // once. Two switches follow: the minimal view, and what comes next on the
  // full screen. The screens come from the shell (`display.screens`), read again
  // when the window gets the focus back, as one may have been plugged in; a
  // system that places the windows itself (Wayland) offers no screen.
  import type { Send } from "../bridge/send";
  import type { DisplayMode } from "../protocol/DisplayMode";
  import type { HudState } from "../stores/hud";
  import { texts } from "../texts";
  import type { SelectOption } from "../ui/Select.svelte";
  import DisplayRow from "./DisplayRow.svelte";
  import SwitchRow from "./SwitchRow.svelte";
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
  const MODES: readonly DisplayMode[] = ["fullscreen", "borderless", "windowed"];
  const modes: SelectOption<DisplayMode>[] = $derived(MODES.map((mode) => ({ value: mode, label: words.mode.names[mode] })));

  // The section stays mounted on one core: `send` never changes.
  // svelte-ignore state_referenced_locally
  const choice = new DisplayChoice(send, () => hud.settings);
  let known = $state<Screens | null>(null);
  let unread = $state(false);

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

  void choice.load();
  void readScreens();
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
    <SwitchRow
      title={words.minimalView.title}
      description={words.minimalView.help}
      status={choice.problem?.field === "minimalView" ? choice.problem.text : null}
      problem
      checked={shown.minimalView}
      onchange={(on) => void choice.choose("minimalView", { minimalView: on })}
    />
    <SwitchRow
      title={words.upcoming.title}
      description={words.upcoming.help}
      note={words.upcoming.calendarNote}
      status={choice.problem?.field === "hideUpcoming" ? choice.problem.text : null}
      problem
      checked={!shown.hideUpcoming}
      onchange={(on) => void choice.choose("hideUpcoming", { hideUpcoming: !on })}
    />
  {/if}
</div>
{#if unread}<p class="text-caption unread" role="status">{words.screensUnknown}</p>{/if}

<style>
  .rows {
    display: flex;
    flex-direction: column;
    margin-top: var(--space-16);
  }

  .unread {
    margin: var(--space-12) 0 0;
  }
</style>
