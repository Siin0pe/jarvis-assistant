<script lang="ts">
  // `?demo=onboarding_mockup&step=<key>&theme=<dark|light>` (JAR-255):
  // the first launch's mockups, one step or error case at a time, drawn in
  // the HUD's visual system. Static: the buttons move between the mockup's
  // steps and its theme, no command and no core. The capture bench names the
  // step and the theme, so a still image is always one named screen. Dev only.
  import MockupShell from "./onboarding/MockupShell.svelte";
  import StepBody from "./onboarding/StepBody.svelte";
  import {
    nextStep,
    previousStep,
    stepFrom,
    themeFrom,
    type StepKey,
    type ThemeName,
  } from "./onboarding/data";
  import "./onboarding/mockup.css";

  const params = new URLSearchParams(location.search);
  let step = $state<StepKey>(stepFrom(params.get("step")));
  let theme = $state<ThemeName>(themeFrom(params.get("theme")));

  /** Moves to `target`; the end of the last step goes back to the first. */
  function go(target: StepKey | null): void {
    step = target ?? "bienvenue";
  }
</script>

<MockupShell
  {step}
  {theme}
  onstep={(target) => (step = target)}
  onnext={() => go(nextStep(step))}
  onprevious={() => go(previousStep(step))}
  ontheme={() => (theme = theme === "dark" ? "light" : "dark")}
>
  <StepBody {step} />
</MockupShell>
