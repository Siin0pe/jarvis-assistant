<script lang="ts">
  // `?demo=journey&step=<id>&theme=<dark|light>&mic=<state>&wake=<passed>&t=<ms>`:
  // the journey's frame on a demo core
  // that goes back any number of steps or one forward, so the capture bench
  // takes each step in both themes.
  //
  // `mic` plays the microphone step's states: `empty` (no microphone),
  // `failed` (the list cannot be read), `chosen` (a USB headset chosen),
  // `heard` (one "Jarvis" was heard) and `timeout` (the 8 s wait elapsed).
  //
  // « Le modèle » reads `&card=4|16` (the card the core found),
  // `&chosen=1` (a profile recorded by the user), `&custom=1` (a GGUF file
  // brought at an earlier launch) and `&gguf=bad` (the picker gives a file
  // the core refuses, as a first file would be).
  //
  // `&recognition=heavy` chooses the heavy recognition model, still
  // downloading (61 %) beside the language model, and
  // `&recognition=installed` the same model once every listening model is
  // in: the microphone step's list and the rail's bar follow it.
  //
  // « Langue et voix » reads the language of `&lang=en` and the
  // voices of `models.lock`: `&voice=missing` makes every voice of the
  // language still to download.
  //
  // `wake=passed` takes the frame through « Le micro » and on to « Prêt »
  // with no "Jarvis" heard, as the core's next move would: the ready step
  // then says the wake word was not tried. The shortcuts are the
  // `shortcut.list` fixture, as the core reports them. Dev only.
  import { onMount } from "svelte";
  import type { Send } from "../bridge/send";
  import type { CatalogueModel } from "../protocol/CatalogueModel";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { CoreSettings } from "../protocol/CoreSettings";
  import type { MachineState } from "../protocol/MachineState";
  import type { ModelInstall } from "../protocol/ModelInstall";
  import type { ModelItem } from "../protocol/ModelItem";
  import type { GraphicsCard } from "../protocol/GraphicsCard";
  import type { Processor } from "../protocol/Processor";
  import type { ModelProfile } from "../protocol/ModelProfile";
  import type { OnboardingState } from "../protocol/OnboardingState";
  import type { OnboardingStep } from "../protocol/OnboardingStep";
  import type { ShortcutStatus } from "../protocol/ShortcutStatus";
  import type { WakeSource } from "../protocol/WakeSource";
  import type { PickFile, PickFolder } from "../screens/pick";
  import type { VoiceInfo } from "../protocol/VoiceInfo";
  import autostartAsk from "../protocol/fixtures/outcomes/autostart.ask.json";
  import shortcutsFixture from "../protocol/fixtures/outcomes/shortcut.list.json";
  import Journey from "../screens/Journey.svelte";
  import type { Since } from "../stores/hud";
  import { installAt, ONBOARDING_STILL_MS } from "./install";
  import { demoSend } from "./outcomes";
  import { parseDemoParams } from "./params";

  // The demo plays the core: the order is the one `OnboardingStep` declares
  // (`jarvis-protocol`), and the HUD receives it, never owning it.
  const STEPS: OnboardingStep[] = [
    "folder",
    "welcome",
    "machine",
    "model",
    "voice",
    "microphone",
    "download",
    "ready",
  ];
  const query = new URLSearchParams(location.search);
  const asked = query.get("step");
  const step = STEPS.find((one) => one === asked) ?? STEPS[0];
  /** The microphone step's state, as `&mic=<state>`. */
  const mic = query.get("mic");
  /** The microphone step was passed without a "Jarvis" (`&wake=passed`). */
  const passed = query.get("wake") === "passed";
  // The app sets this from `theme.changed`; the demo page has no core to ask.
  document.documentElement.dataset.theme = query.get("theme") === "light" ? "light" : "dark";

  /**
   * The machine the demo core reports, by `&machine=`: a healthy
   * RTX 5080 beside a Ryzen 9 by default, or one of the three cases the
   * machine step explains. The laptop without a graphics card gives no core
   * count, as a system that does not report it.
   */
  function machineFrom(asked: string | null): MachineState {
    const card = (name: string, vramTotalMib: number, driverVersion: string): GraphicsCard => ({
      name,
      backend: "cuda",
      vramTotalMib,
      vramFreeMib: vramTotalMib - 1_024,
      driverVersion,
    });
    const ryzen: Processor = { name: "AMD Ryzen 9 9950X 16-Core Processor", cores: 16, threads: 32, avx2: true };
    switch (asked) {
      case "none":
        return {
          card: null,
          processor: { name: "Intel(R) Core(TM) Ultra 7 155U", cores: null, threads: 14, avx2: true },
          memoryTotalMib: 16_067,
          driverMinimum: 580,
          driverTooOld: false,
          proposedProfile: "4gb",
          belowSmallestTier: false,
          recommendedRecognition: "medium",
        };
      case "small":
        return {
          card: card("NVIDIA GeForce GTX 1650", 3_583, "580.65.06"),
          processor: { name: "Intel(R) Core(TM) i5-9400F CPU @ 2.90GHz", cores: 6, threads: 6, avx2: true },
          memoryTotalMib: 16_310,
          driverMinimum: 580,
          driverTooOld: false,
          proposedProfile: "4gb",
          belowSmallestTier: true,
          recommendedRecognition: "medium",
        };
      case "old":
        return {
          card: card("NVIDIA GeForce RTX 5080", 16_303, "570.86"),
          processor: ryzen,
          memoryTotalMib: 65_154,
          driverMinimum: 580,
          driverTooOld: true,
          proposedProfile: "16gb-qwen4",
          belowSmallestTier: false,
          recommendedRecognition: "medium",
        };
      default:
        return {
          card: card("NVIDIA GeForce RTX 5080", 16_303, "580.65.06"),
          processor: ryzen,
          memoryTotalMib: 65_154,
          driverMinimum: 580,
          driverTooOld: false,
          proposedProfile: "16gb-qwen4",
          belowSmallestTier: false,
          recommendedRecognition: "medium",
        };
    }
  }

  const params = parseDemoParams(location.search);
  const atMs = params?.atMs ?? ONBOARDING_STILL_MS;
  /** The recognition model asked by `&recognition=`, `null` for the light one. */
  const recognition = query.get("recognition");
  const install: ModelInstall = withRecognition(installAt(atMs), recognition);

  /**
   * The heavy recognition model's 490 Mo beside the others: at 61 % while
   * `heavy`, and every listening model in once `installed`.
   */
  function withRecognition(base: ModelInstall, asked: string | null): ModelInstall {
    if (asked !== "heavy" && asked !== "installed") return base;
    const total = 490_000_000;
    const items: ModelItem[] = [
      ...base.items.map((item) =>
        asked === "installed" && item.part === "listening"
          ? { ...item, status: { state: "ready" as const }, doneBytes: item.totalBytes }
          : item,
      ),
      {
        modelId: "parakeet-tdt-0.6b-v3-int8",
        part: "listening",
        lang: null,
        status: asked === "heavy" ? { state: "downloading" } : { state: "ready" },
        doneBytes: asked === "heavy" ? Math.round(total * 0.61) : total,
        totalBytes: total,
      },
    ];
    return {
      ...base,
      items,
      doneBytes: items.reduce((sum, item) => sum + item.doneBytes, 0),
      totalBytes: items.reduce((sum, item) => sum + item.totalBytes, 0),
    };
  }

  // The card and the model step's catalogue, as `models.lock` and the
  // research note give them; the sizes and the memory are the real ones.
  // The card is the machine step's (`&machine=`); `&card=4` is its short
  // form for a 4 GB card. The catalogue's `fits` follows the proposed tier.
  const machine = machineFrom(query.get("machine") ?? (query.get("card") === "4" ? "small" : null));
  const cardGib = Number.parseInt(machine.proposedProfile ?? "4", 10);
  const catalogue: CatalogueModel[] = [
    { profile: "4gb", name: "Qwen3.5-4B", downloadBytes: 3_413_361_504, vramMib: 4_301, contextBytesPerToken: 17_408, cardGib: 4, strength: "toolUse", fits: cardGib >= 4, fitsDisk: true },
    { profile: "8gb", name: "Qwen3.5-9B", downloadBytes: 6_598_688_544, vramMib: 6_861, contextBytesPerToken: 17_408, cardGib: 8, strength: "balanced", fits: cardGib >= 8, fitsDisk: true },
    { profile: "12gb", name: "Qwen3.5-9B", downloadBytes: 10_445_668_128, vramMib: 10_035, contextBytesPerToken: 17_408, cardGib: 12, strength: "precision", fits: cardGib >= 12, fitsDisk: true },
    { profile: "16gb-qwen4", name: "Qwen4-35B-A3B", downloadBytes: 37_912_595_968, vramMib: 15_360, contextBytesPerToken: 10_880, cardGib: 16, strength: "fastLarge", fits: cardGib >= 16, fitsDisk: true },
    { profile: "16gb", name: "Qwen3.8-27B", downloadBytes: 14_074_000_992, vramMib: 14_848, contextBytesPerToken: 34_816, cardGib: 16, strength: "largeDense", fits: cardGib >= 16, fitsDisk: true },
    { profile: "32gb", name: "Qwen4-35B-A3B", downloadBytes: 33_512_032_704, vramMib: 21_709, contextBytesPerToken: 10_880, cardGib: 32, strength: "mostCapable", fits: false, fitsDisk: true },
  ];

  const broughtPath = "/home/user/Models/my-model.gguf";
  const customProfile: ModelProfile = {
    name: "custom",
    origin: { kind: "brought", modelPath: broughtPath },
    baseUrl: "http://127.0.0.1:8080",
    model: "my-model.gguf",
    mmproj: null,
    ctxSize: 32_768,
    local: true,
  };
  const custom = query.get("custom") === "1";
  const profileChosen = query.get("chosen") === "1" || custom;
  const active = custom ? "custom" : "8gb";
  const profiles = custom ? [...catalogueProfiles(), customProfile] : catalogueProfiles();

  // `&wake=passed` starts on « Le micro » for the frame to see it, then the
  // demo core moves to « Prêt » at once, as `onboarding.go` would after the
  // download: the ready step's word about the wake word needs that visit.
  let journey = $state<OnboardingState>({
    steps: STEPS,
    step: passed ? "microphone" : step,
    open: true,
    relaunched: false,
    machine,
    models: catalogue,
    profileChosen,
    modelsFolder: {
      folder: "/home/user/.local/share/Jarvis/models",
      disk: "/",
      freeBytes: 84_000_000_000,
      neededBytes: 14_074_000_992,
      changeable: true,
      lighterModel: false,
    },
  });

  /** The shortcut list of the core's own fixture, as the HUD keeps it. */
  const shortcuts: ShortcutStatus[] = (
    shortcutsFixture as unknown as { shortcuts: ShortcutStatus[] }
  ).shortcuts;

  /** The microphone the demo core keeps; the settings carry it. */
  let chosenDevice = mic === "chosen" ? "alsa:usb-headset" : null;
  /** The last wake, as `listen.woke` would carry it. */
  let woke = $state<Since<WakeSource> | null>(null);

  /** The level the step draws at `ms` of the demo clock, 0 to 100. */
  function levelAt(ms: number): number {
    return Math.round(48 + 22 * Math.sin(ms / 520));
  }

  const level = mic === "empty" ? 0 : levelAt(atMs);

  // The core's settings, as `settings.get` gives them (`jarvis-protocol`'s
  // mock): the language follows the address.
  const missing = query.get("voice") === "missing";
  let settings = $state<CoreSettings>({
    revision: 4,
    language: query.get("lang") === "en" ? "en" : "fr",
    idleTimeoutMs: 8_000,
    autoPauseMs: 60_000,
    followUpMs: 20_000,
    wakeWord: true,
    pushToTalk: false,
    inputDevice: null,
    voices: {},
    voiceOutput: true,
    echoCancellation: true,
    recognitionModel: recognition === "heavy" || recognition === "installed" ? "heavy" : "light",
    thinking: false,
    memory: true,
    quietHours: null,
    autoUpdateCheck: true,
    updateChannel: "live",
    reducedMotion: false,
    showTelemetry: true,
    functionBar: "left",
    display: { mode: "fullscreen", screen: null, resolution: null, windowSize: null, hiddenHomeLines: [], minimalView: false },
    screenReading: "fast",
    contextSize: "automatic",
    graphics: "automatic",
    toolSearch: true,
    shortcuts: {
      wake: "Control+Space",
      pause: "Control+Shift+KeyP",
      stop: "Control+Shift+KeyS",
    },
  });

  // The voices of `models.lock`, as `voice.list` gives them, downloaded;
  // `voice=missing` leaves the language's voices to download, as a first
  // start that is still installing them.
  const voices: VoiceInfo[] = [
    {
      id: "pocket-tts-fr-estelle",
      lang: "fr",
      name: "Estelle",
      installed: !missing,
    },
    { id: "pocket-tts-en-azelma", lang: "en", name: "Azelma", installed: true },
  ];

  const moved = (next: OnboardingState): CommandOutcome => ({ status: "onboarding", onboarding: next });

  /** The catalogue's profiles, as `profile.list` gives them. */
  function catalogueProfiles(): ModelProfile[] {
    return catalogue.map((model) => ({
      name: model.profile,
      origin: { kind: "catalogue", modelId: model.profile },
      baseUrl: "http://127.0.0.1:8080",
      model: `${model.name}.gguf`,
      mmproj: null,
      ctxSize: 32_768,
      local: true,
    }));
  }

  const bad = query.get("gguf") === "bad";
  const pick: PickFile = async () =>
    bad ? "/home/user/Models/notes.txt" : broughtPath;

  const pickFolder: PickFolder = async () => "/mnt/data";

  const send: Send = async (command) => {
    switch (command.type) {
      case "autostart.get":
        return autostartAsk as CommandOutcome;
      case "onboarding.get":
        return moved(journey);
      case "profile.list":
        return { status: "profiles", profiles, active };
      case "profile.select":
        return { status: "accepted" };
      case "profile.add":
        if (bad) {
          return { status: "rejected", error: { code: "not_a_gguf", path: command.path } };
        }
        return {
          status: "profile_added",
          profiles: [...catalogueProfiles(), customProfile],
          active,
          exceedsCard: false,
        };
      case "onboarding.go": {
        const from = STEPS.indexOf(journey.step);
        const to = STEPS.indexOf(command.step);
        // As the core: any earlier step, the current one, or the next one only.
        if (to >= 0 && (to <= from || to === from + 1)) {
          journey = { ...journey, step: command.step };
          return moved(journey);
        }
        return {
          status: "rejected",
          error: {
            code: "onboarding_refused",
            step: command.step,
            reason: "the demo core only goes back, or one step forward",
          },
        };
      }
      case "onboarding.finish":
        journey = { ...journey, open: false };
        return moved(journey);
      case "onboarding.restart":
        return moved(journey);
      case "onboarding.models_folder": {
        const folder = `${command.folder}/Jarvis/models`;
        journey = {
          ...journey,
          modelsFolder: {
            folder,
            disk: "/",
            freeBytes: 120_000_000_000,
            neededBytes: journey.modelsFolder?.neededBytes ?? null,
            changeable: true,
            lighterModel: false,
          },
        };
        return moved(journey);
      }
      // The microphone step's two commands: the list, as the system gives it
      // (or empty, or unreadable), and the settings, where the choice lives.
      case "audio.devices":
        if (mic === "empty") return { status: "audio_devices", devices: [] };
        if (mic === "failed") {
          return { status: "rejected", error: { code: "unavailable", command: "audio.devices" } };
        }
        return demoSend(command);
      case "settings.get":
        return { status: "settings", settings: { ...settings, inputDevice: chosenDevice } };
      case "settings.update":
        settings = { ...command.settings, revision: settings.revision + 1 };
        chosenDevice = command.settings.inputDevice;
        return { status: "accepted" };
      case "voice.list":
        return { status: "voices", voices };
      case "voice.test":
        return { status: "accepted" };
      default:
        return demoSend(command);
    }
  };

  // The microphone step reports a wake once it is mounted, never before (as
  // the core does); the bad GGUF's state is a click away, for the bench.
  // `&wake=passed` first shows « Le micro », then moves on to « Prêt » as the
  // core's `onboarding.go` would, so the ready step saw the microphone step.
  onMount(() => {
    if (mic === "heard") woke = { value: "wake_word", sinceMs: 400 };
    if (passed) setTimeout(() => (journey = { ...journey, step: "ready" }), 0);
    if (bad) {
      const button = document.querySelector<HTMLButtonElement>("[data-model-bring='true']");
      button?.click();
    }
  });
</script>

<Journey
  journey={journey}
  {install}
  profile={active}
  {level}
  {woke}
  {settings}
  {shortcuts}
  {send}
  {pick}
  {pickFolder}
  waitMs={mic === "timeout" ? 0 : undefined}
/>
