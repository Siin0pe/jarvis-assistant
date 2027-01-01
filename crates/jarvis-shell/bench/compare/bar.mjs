import { pair } from "../compare-rules.mjs";

const RECT = ["left", "top", "width", "height"];
const TYPE = ["font-size", "font-weight", "color"];

const ENTRY = pair("entry.box", "#main .bar", ".fullscreen footer .entry .composer", RECT);
const INPUT = pair(
  "entry.input",
  "#say",
  ".fullscreen footer .composer input, .fullscreen footer .composer textarea",
  [...RECT, "font-size", "color", "background-color"],
);
const MAIN = pair(
  "entry.action",
  "#b-main",
  ".fullscreen footer .composer button.primary",
  [...RECT, ...TYPE],
);
const MIC = pair("mic.toggle", "#b-mic", ".fullscreen footer .microphone .toggle", [...RECT, "color"]);
const SOUND = pair("sound.toggle", "#b-sound", ".fullscreen footer .voice-output button", [...RECT, "color"]);
const CHIP = pair(
  "files.chip",
  "#main .tray .chip",
  ".fullscreen footer .composer .tray .chip",
  // No width: the two sides attach files with different names.
  ["left", "top", "height", ...TYPE, "background-color"],
);
const BASE = [ENTRY, INPUT, MAIN, MIC, SOUND];

const full = (fixture, t, query) => ({ demo: "edges", query: { fixture, ...query }, t });

export default {
  name: "bar",
  states: [
    { name: "rest", mockup: "rest", demo: full("rest", 2000), pairs: BASE },
    { name: "typing", mockup: "typing", demo: { demo: "fullscreen", query: { fixture: "typed_stop", sound: "on" }, t: 1800 }, pairs: BASE },
    { name: "files", mockup: "files", demo: { demo: "fullscreen", query: { fixture: "attached_files", sound: "on" }, t: 2700 }, pairs: [...BASE, CHIP] },
    { name: "thinking", mockup: "thinking", demo: full("thinking", 2000), pairs: BASE },
    { name: "speaking", mockup: "speaking", demo: full("speaking", 2000), pairs: BASE },
    { name: "listening", mockup: "listening", demo: full("listening", 2000), pairs: BASE },
    { name: "muted", mockup: "muted", demo: full("microphone_modes", 1500), pairs: BASE },
    { name: "soundoff", mockup: "soundoff", demo: full("rest", 2000, { sound: "off" }), pairs: BASE },
    { name: "ptt", mockup: "ptt", demo: full("microphone_modes", 4500), pairs: BASE },
    { name: "nomic", mockup: "nomic", demo: full("rest", 2000, { mic: "none" }), pairs: BASE },
    { name: "voicefail", mockup: "voicefail", demo: full("rest", 2000, { mic: "failed" }), pairs: BASE },
    { name: "down", mockup: "down", demo: full("model_down", 2500), pairs: BASE },
  ],
};
