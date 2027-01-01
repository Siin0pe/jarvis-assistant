// What the entry's one button does, from what Jarvis does and what waits in
// the field: it stops an answer, sends a request, or else talks.

import type { VoiceHealth } from "../../protocol/VoiceHealth";
import type { VoiceMode } from "../../protocol/VoiceMode";
import { texts } from "../../texts";
import type { IconName } from "../../ui/icons";

/** `talk` opens listening, `pause` puts it off, `hold` is push to talk. */
export type ActionKind = "talk" | "pause" | "hold" | "send" | "stop";

export interface Action {
  kind: ActionKind;
  icon: IconName;
  label: string;
  /** Nobody would hear: the button says why, and a press does nothing. */
  off: boolean;
  /** Lit: Jarvis listens. */
  lit: boolean;
  /** Whether a hold started on this button may go on. */
  holds: boolean;
}

export interface Around {
  /** A turn runs, or Jarvis's voice sounds. */
  answering: boolean;
  /** Text or a file waits to be sent. */
  waiting: boolean;
  listening: boolean;
  /** Whether the model can answer a request (`canAnswer`). */
  ready: boolean;
  /** `null` until the core said it. */
  mode: VoiceMode | null;
  voice: VoiceHealth | null;
}

/** Why nobody would hear a word; `null` when Jarvis would. */
function deaf({ ready, mode, voice }: Around): string | null {
  if (!ready) return texts.entry.modelNotReady;
  if (mode === "muted") return texts.microphone.muted;
  if (mode === null || voice === null) return texts.microphone.starting;
  if (voice.state === "no_device") return texts.microphone.noDevice;
  if (voice.state === "failed") return texts.microphone.unavailable;
  return null;
}

export function primaryAction(around: Around): Action {
  const why = deaf(around);
  const holds = why === null && around.mode === "ptt";
  const action = (kind: ActionKind, icon: IconName, label: string, off = false, lit = false): Action => ({
    kind,
    icon,
    label,
    off,
    lit,
    holds,
  });
  if (around.answering) return action("stop", "stop", texts.entry.stop);
  if (around.ready && around.waiting) return action("send", "send", texts.entry.send);
  if (holds) return action("hold", "talk", texts.microphone.hold, false, around.listening);
  if (around.listening) return action("pause", "talk", texts.entry.stopListening, false, true);
  return action("talk", "talk", why ?? texts.microphone.talk, why !== null);
}
