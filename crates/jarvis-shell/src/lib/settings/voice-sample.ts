// The voices' samples: the voice test's sentence spoken with each voice by
// Jarvis's own voice engine when the release is built
// (.github/workflows/voice-samples.yml), and shipped in the HUD as
// `voice-samples/<id>.ogg`. « Écouter un essai » plays the chosen voice's
// while its model is not downloaded: the user hears it at once, offline.

/** Where a voice's sample sits in the HUD. */
export function samplePath(voiceId: string): string {
  return `/voice-samples/${encodeURIComponent(voiceId)}.ogg`;
}

/**
 * Plays a voice's sample: `true` once it plays, `false` when the HUD has
 * none for this voice (a build without samples) or it cannot be played.
 */
export type PlaySample = (voiceId: string) => Promise<boolean>;

/**
 * A player of samples: a new one stops the one still playing, so two
 * presses never speak over each other.
 *
 * @param audio Makes the element that plays a file; the webview's `Audio`
 *   unless a test passes another.
 */
export function samplePlayer(
  audio: (src: string) => HTMLAudioElement = (src) => new Audio(src),
): PlaySample {
  let playing: HTMLAudioElement | null = null;
  return async (voiceId) => {
    playing?.pause();
    const element = audio(samplePath(voiceId));
    playing = element;
    try {
      // Rejected when the file is missing or its format is not played.
      await element.play();
      return true;
    } catch {
      if (playing === element) playing = null;
      return false;
    }
  };
}

/** The HUD's player of samples. */
export const playSample: PlaySample = samplePlayer();
