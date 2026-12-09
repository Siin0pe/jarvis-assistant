<script lang="ts">
  // `?demo=journey&step=<id>&theme=<dark|light>&t=<ms>` (JAR-263): the
  // journey's frame on a demo core that moves one step at a time, so the
  // capture bench takes each step in both themes. Dev only.
  import type { Send } from "../bridge/send";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { ModelInstall } from "../protocol/ModelInstall";
  import type { OnboardingState } from "../protocol/OnboardingState";
  import type { OnboardingStep } from "../protocol/OnboardingStep";
  import Journey from "../screens/Journey.svelte";
  import { installAt, ONBOARDING_STILL_MS } from "./install";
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
  // The app sets this from `theme.changed`; the demo page has no core to ask.
  document.documentElement.dataset.theme = query.get("theme") === "light" ? "light" : "dark";

  const params = parseDemoParams(location.search);
  const install: ModelInstall = installAt(params?.atMs ?? ONBOARDING_STILL_MS);
  let journey = $state<OnboardingState>({ steps: STEPS, step, open: true, relaunched: false });

  const moved = (next: OnboardingState): CommandOutcome => ({ status: "onboarding", onboarding: next });

  const send: Send = async (command) => {
    switch (command.type) {
      case "onboarding.get":
        return moved(journey);
      case "onboarding.go": {
        const from = STEPS.indexOf(journey.step);
        const to = STEPS.indexOf(command.step);
        // As the core: a step back, or the next one only.
        if (to === from - 1 || to === from + 1) {
          journey = { ...journey, step: command.step };
          return moved(journey);
        }
        return {
          status: "rejected",
          error: {
            code: "onboarding_refused",
            step: command.step,
            reason: "the demo core only moves one step at a time",
          },
        };
      }
      case "onboarding.finish":
        journey = { ...journey, open: false };
        return moved(journey);
      case "onboarding.restart":
        return moved(journey);
      default:
        return { status: "rejected", error: { code: "unavailable", command: command.type } };
    }
  };
</script>

<Journey journey={journey} {install} {send} />
