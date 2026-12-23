// The microphone's mode as the full screen shows it, and what its button
// asks. The core decides the mode and keeps `pushToTalk`: this only reads
// them (ADR-0124).

import type { CoreSettings } from "../../protocol/CoreSettings";
import type { VoiceMode } from "../../protocol/VoiceMode";

/** What a click on the microphone asks: cut it, or open it in the mode the settings keep. */
export function clicked(mode: VoiceMode, settings: Pick<CoreSettings, "pushToTalk">): VoiceMode {
  if (mode !== "muted") return "muted";
  return settings.pushToTalk ? "ptt" : "listen";
}
