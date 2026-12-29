// The two short sounds of the microphone's button: falling when it is cut,
// rising when it opens. Made by Web Audio, so there is no file to ship or
// to allow in the CSP.

/** Two notes each, in Hz: a fifth, told apart by its direction alone. */
const NOTES = { cut: [660, 440], open: [440, 660] } as const;

/** How long a note lasts, in seconds, and how loud it gets, 0 to 1. */
const NOTE_S = 0.07;
const GAIN = 0.08;

/** What the microphone just did. */
export type Tone = keyof typeof NOTES;

/** Plays a tone; one that cannot play is only logged. */
export type PlayTone = (tone: Tone) => void;

/**
 * A player of tones over one audio context, made at the first tone.
 *
 * @param context Makes the context; the webview's unless a test passes another.
 */
export function tonePlayer(context: () => AudioContext = () => new AudioContext()): PlayTone {
  let audio: AudioContext | null = null;
  return (tone) => {
    try {
      audio ??= context();
      // The webview suspends a context it did not hear for a while.
      if (audio.state === "suspended") {
        audio.resume().catch((error: unknown) => console.error("the microphone's sound did not play", error));
      }
      const oscillator = audio.createOscillator();
      const gain = audio.createGain();
      const from = audio.currentTime;
      const end = from + NOTES[tone].length * NOTE_S;
      NOTES[tone].forEach((hz, i) => oscillator.frequency.setValueAtTime(hz, from + i * NOTE_S));
      // Up and down in 10 ms: a sudden start or end clicks.
      gain.gain.setValueAtTime(0, from);
      gain.gain.linearRampToValueAtTime(GAIN, from + 0.01);
      gain.gain.setValueAtTime(GAIN, end - 0.01);
      gain.gain.linearRampToValueAtTime(0, end);
      oscillator.connect(gain).connect(audio.destination);
      oscillator.start(from);
      oscillator.stop(end);
    } catch (error: unknown) {
      console.error("the microphone's sound did not play", error);
    }
  };
}

/** The HUD's player of tones. */
export const playTone: PlayTone = tonePlayer();
