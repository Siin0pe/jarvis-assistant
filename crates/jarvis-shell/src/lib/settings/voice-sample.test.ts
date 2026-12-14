import { describe, expect, it, vi } from "vitest";
import { samplePath, samplePlayer } from "./voice-sample";

/** An element whose `play` resolves, or rejects as a missing file does. */
function element(plays: boolean) {
  return {
    play: vi.fn(() =>
      plays ? Promise.resolve() : Promise.reject(new DOMException("no source", "NotSupportedError")),
    ),
    pause: vi.fn(),
  };
}

describe("samplePath", () => {
  it("names the voice's file in the HUD", () => {
    expect(samplePath("pocket-tts-fr-estelle")).toBe("/voice-samples/pocket-tts-fr-estelle.ogg");
  });

  it("keeps an id inside the samples' folder", () => {
    expect(samplePath("../x")).toBe("/voice-samples/..%2Fx.ogg");
  });
});

describe("samplePlayer", () => {
  it("plays the chosen voice's sample", async () => {
    const made: string[] = [];
    const one = element(true);
    const play = samplePlayer((src) => {
      made.push(src);
      return one as unknown as HTMLAudioElement;
    });
    await expect(play("pocket-tts-en-azelma")).resolves.toBe(true);
    expect(made).toEqual(["/voice-samples/pocket-tts-en-azelma.ogg"]);
    expect(one.play).toHaveBeenCalledOnce();
  });

  it("says so when the HUD has no sample for the voice", async () => {
    const play = samplePlayer(() => element(false) as unknown as HTMLAudioElement);
    await expect(play("a-voice-without-a-sample")).resolves.toBe(false);
  });

  it("stops the sample still playing before the next one", async () => {
    const first = element(true);
    const second = element(true);
    const elements = [first, second];
    const play = samplePlayer(() => elements.shift() as unknown as HTMLAudioElement);
    await play("pocket-tts-fr-estelle");
    await play("pocket-tts-fr-estelle");
    expect(first.pause).toHaveBeenCalledOnce();
    expect(second.pause).not.toHaveBeenCalled();
  });
});
