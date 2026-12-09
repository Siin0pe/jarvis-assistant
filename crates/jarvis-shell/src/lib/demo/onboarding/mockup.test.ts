// The onboarding mockups' screens (JAR-255): each step's heading and its two
// ways out, the four error cases, and the accessible controls of the steps
// that have some. Front test, run by `npm test`.
// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";

import { find, render, text } from "../../ui/test/mount";
import DownloadSteps from "./DownloadSteps.svelte";
import MockupShell from "./MockupShell.svelte";
import SetupSteps from "./SetupSteps.svelte";
import VoiceSteps from "./VoiceSteps.svelte";
import { ERRORS, STEPS, nextLabel, previousLabel, stepOf, type StepKey } from "./data";

/** The shared card around a step, without its body. */
function shell(step: StepKey): HTMLElement {
  return render(MockupShell, {
    step,
    theme: "dark",
    onstep: () => {},
    onnext: () => {},
    onprevious: () => {},
    ontheme: () => {},
    children: text(""),
  });
}

describe("the onboarding mockup's card", () => {
  it("draws every step and error case with its heading and its two ways out", () => {
    for (const step of [...STEPS, ...ERRORS]) {
      const root = shell(step.key);
      expect(find(root, "h1").textContent).toBe(stepOf(step.key).title);
      const labels = [...root.querySelectorAll("button")].map((button) => button.textContent?.trim());
      expect(labels).toContain(nextLabel(step.key));
      expect(labels).toContain(previousLabel(step.key));
    }
  });

  it("offers the four error cases under the card", () => {
    const nav = find(shell("bienvenue"), "nav");
    expect([...nav.querySelectorAll("button")].map((button) => button.textContent?.trim())).toEqual(
      ERRORS.map((step) => step.label),
    );
  });
});

describe("the onboarding mockup's controls", () => {
  it("shows the five model choices, exactly one checked, and a file input", () => {
    const root = render(SetupSteps, { step: "modele" });
    const radios = [...root.querySelectorAll<HTMLInputElement>('input[type="radio"]')];
    expect(radios).toHaveLength(5);
    expect(radios.filter((radio) => radio.checked)).toHaveLength(1);
    expect(root.querySelector('input[type="file"]')).not.toBeNull();
  });

  it("labels the microphone list and gives its level to a meter", () => {
    const root = render(VoiceSteps, { step: "micro" });
    expect(find<HTMLSelectElement>(root, "select").id).toBe("mockup-micro");
    expect(root.querySelector('label[for="mockup-micro"]')).not.toBeNull();
    expect(find(root, '[role="meter"]').getAttribute("aria-valuenow")).toBe("62");
  });

  it("shows the download's progress and the default shortcuts", () => {
    const download = render(DownloadSteps, { step: "telechargement" });
    expect(find(download, '[role="progressbar"]').getAttribute("aria-valuenow")).toBe("60");
    expect(download.textContent).toContain("8,1 Go sur 13,4 Go (exemple)");

    const ready = render(DownloadSteps, { step: "pret" });
    expect(ready.textContent).toContain("Ctrl");
    expect(ready.textContent).toContain("Espace");
  });
});
