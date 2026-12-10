<script lang="ts">
  // `?demo=journey&step=<id>&theme=<dark|light>&mic=<state>&t=<ms>` (JAR-263,
  // JAR-267): the journey's frame on a demo core that goes back any number of
  // steps or one forward, so the capture bench takes each step in both themes.
  // `mic` plays the microphone step's states: `empty` (no microphone),
  // `failed` (the list cannot be read), `chosen` (a USB headset chosen),
  // `heard` (one « Jarvis » was heard) and `timeout` (the 8 s wait elapsed).
  // Dev only.
  import { onMount } from "svelte";
  import type { Send } from "../bridge/send";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { MachineState } from "../protocol/MachineState";
  import type { ModelInstall } from "../protocol/ModelInstall";
  import type { NvidiaCard } from "../protocol/NvidiaCard";
  import type { OnboardingState } from "../protocol/OnboardingState";
  import type { OnboardingStep } from "../protocol/OnboardingStep";
  import type { WakeSource } from "../protocol/WakeSource";
  import Journey from "../screens/Journey.svelte";
  import type { Since } from "../stores/hud";
  import { installAt, ONBOARDING_STILL_MS } from "./install";
  import { demoSend } from "./outcomes";
  import { parseDemoParams } from "./params";

  // The demo plays the core: the order is the one `OnboardingStep` declares
  // (`jarvis-protocol`), and the HUD receives it, never owning it.
  const STEPS: OnboardingStep[] = [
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
  // The app sets this from `theme.changed`; the demo page has no core to ask.
  document.documentElement.dataset.theme = query.get("theme") === "light" ? "light" : "dark";

  /**
   * The machine the demo core reports, by `&machine=` (JAR-264): a healthy
   * RTX 5080 by default, or one of the three cases the machine step explains.
   */
  function machineFrom(asked: string | null): MachineState {
    const card = (name: string, vramTotalMib: number, driverVersion: string): NvidiaCard => ({
      name,
      vramTotalMib,
      vramFreeMib: vramTotalMib - 1_024,
      driverVersion,
    });
    switch (asked) {
      case "none":
        return {
          card: null,
          driverMinimum: 580,
          driverTooOld: false,
          proposedProfile: "4gb",
          belowSmallestTier: false,
        };
      case "small":
        return {
          card: card("NVIDIA GeForce GTX 1650", 3_583, "580.65.06"),
          driverMinimum: 580,
          driverTooOld: false,
          proposedProfile: "4gb",
          belowSmallestTier: true,
        };
      case "old":
        return {
          card: card("NVIDIA GeForce RTX 5080", 16_303, "570.86"),
          driverMinimum: 580,
          driverTooOld: true,
          proposedProfile: "16gb",
          belowSmallestTier: false,
        };
      default:
        return {
          card: card("NVIDIA GeForce RTX 5080", 16_303, "580.65.06"),
          driverMinimum: 580,
          driverTooOld: false,
          proposedProfile: "16gb",
          belowSmallestTier: false,
        };
    }
  }

  const params = parseDemoParams(location.search);
  const atMs = params?.atMs ?? ONBOARDING_STILL_MS;
  const install: ModelInstall = installAt(atMs);
  let journey = $state<OnboardingState>({
    steps: STEPS,
    step,
    open: true,
    relaunched: false,
    machine: machineFrom(query.get("machine")),
  });

  /** The microphone the demo core keeps; the settings carry it. */
  let chosen = mic === "chosen" ? "alsa:usb-headset" : null;
  /** The last wake, as `listen.woke` would carry it. */
  let woke = $state<Since<WakeSource> | null>(null);

  // A wake after the step opened is what « entendu » means: the demo page
  // reports one once the step is mounted, never before (as the core does).
  onMount(() => {
    if (mic === "heard") woke = { value: "wake_word", sinceMs: 400 };
  });

  /** The level the step draws at `ms` of the demo clock, 0 to 100. */
  function levelAt(ms: number): number {
    return Math.round(48 + 22 * Math.sin(ms / 520));
  }

  const level = mic === "empty" ? 0 : levelAt(atMs);

  const moved = (next: OnboardingState): CommandOutcome => ({ status: "onboarding", onboarding: next });

  // The profile the demo core keeps active, written when the model step is
  // left unchanged (ADR-0072 point 2).
  const profile = "8gb";

  const send: Send = async (command) => {
    switch (command.type) {
      case "onboarding.get":
        return moved(journey);
      case "profile.select":
        return { status: "accepted" };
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
      // The microphone step's two commands: the list, as the system gives it
      // (or empty, or unreadable), and the settings, where the choice lives.
      case "audio.devices":
        if (mic === "empty") return { status: "audio_devices", devices: [] };
        if (mic === "failed") {
          return { status: "rejected", error: { code: "unavailable", command: "audio.devices" } };
        }
        return demoSend(command);
      case "settings.get": {
        const answer = await demoSend(command);
        if (answer.status !== "settings") return answer;
        return { status: "settings", settings: { ...answer.settings, inputDevice: chosen } };
      }
      case "settings.update":
        chosen = command.settings.inputDevice;
        return { status: "accepted" };
      default:
        return demoSend(command);
    }
  };
</script>

<Journey journey={journey} {install} {profile} {level} {woke} {send} waitMs={mic === "timeout" ? 0 : undefined} />
