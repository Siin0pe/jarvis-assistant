// The voice section's microphone row and its processed-microphone warning,
// read from their styles since happy-dom lays nothing out: a long microphone
// name shrinks inside its row instead of overflowing the settings panel
// horizontally, and the warning sits centred under the row.
import { describe, expect, it } from "vitest";
import select from "../ui/Select.svelte?raw";
import processedMicrophone from "./ProcessedMicrophone.svelte?raw";
import voiceSection from "./VoiceSection.svelte?raw";

/** The declarations of the block whose selector is exactly `selector`. */
function declarations(source: string, selector: string): Record<string, string> {
  const css = (source.match(/<style>([\s\S]*)<\/style>/)?.[1] ?? "").replace(/\/\*[\s\S]*?\*\//g, "");
  const block = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].find(
    ([, head]) => head.replace(/\s+/g, " ").trim() === selector,
  );
  if (block === undefined) throw new Error(`no block for ${selector}`);
  return Object.fromEntries(
    block[2]
      .split(";")
      .map((line) => line.split(":").map((part) => part.trim()))
      .filter(([name]) => name),
  );
}

describe("the voice section's microphone layout", () => {
  it("constrains the microphone select and its wrapper so long names never overflow horizontally", () => {
    const devices = declarations(voiceSection, ".devices");
    expect(devices["min-width"]).toBe("0");

    const control = declarations(select, ".select");
    expect(control["min-width"]).toBe("0");
    expect(control["max-width"]).toBe("100%");
  });

  it("centres the processed microphone warning under the Micro row", () => {
    const warning = declarations(voiceSection, ".warning");
    expect(warning["align-items"]).toBe("center");
    expect(warning["text-align"]).toBe("center");

    const processed = declarations(voiceSection, ".warning :global(.processed)");
    expect(processed["max-width"]).toBe("100%");
    expect(processed["align-items"]).toBe("center");
  });

  it("wraps long direct microphone button labels with vertical padding", () => {
    const button = declarations(processedMicrophone, ".processed :global(button)");
    expect(button["max-width"]).toBe("100%");
    expect(button["padding-block"]).toBe("var(--space-6)");
    expect(button["white-space"]).toBe("normal");
    expect(button["overflow-wrap"]).toBe("anywhere");
  });
});
