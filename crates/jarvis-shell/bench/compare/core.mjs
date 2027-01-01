import { pair } from "../compare-rules.mjs";

const RECT = ["left", "top", "width", "height"];

const DISC = pair("disc.box", "#main .disc", ".fullscreen .screen .core .center", [...RECT, "background-color"]);
const WORD = pair(
  "word.text",
  "#main .word",
  ".fullscreen .screen .core .center .title",
  [...RECT, "font-size", "font-weight", "color", "text"],
);
const HINT = pair(
  "hint.text",
  "#main .hint",
  ".fullscreen .screen .core .center .caption",
  [...RECT, "font-size", "color", "text"],
);
const CORE = pair("core.box", "#main .core", ".fullscreen .screen > .core", RECT);
const PAIRS = [CORE, DISC, WORD, HINT];

const full = (fixture, t) => ({ demo: "edges", query: { fixture }, t });

export default {
  name: "core",
  states: [
    { name: "rest", mockup: "rest", demo: full("rest", 2000), pairs: PAIRS },
    { name: "listening", mockup: "listening", demo: full("listening", 2000), pairs: PAIRS },
    { name: "thinking", mockup: "thinking", demo: full("activity_turn", 1500), pairs: PAIRS },
    { name: "speaking", mockup: "speaking", demo: full("speaking", 2000), pairs: PAIRS },
    { name: "card", mockup: "card", demo: full("permission_command", 4000), pairs: PAIRS },
    { name: "card-outside", mockup: "card-outside", demo: full("permission_untrusted", 4000), pairs: PAIRS },
    { name: "paused", mockup: "paused", demo: full("paused", 1000), pairs: PAIRS },
    { name: "starting", mockup: "starting", demo: full("model_starting", 2000), pairs: PAIRS },
    { name: "downloading", mockup: "downloading", demo: { demo: "edges", query: { fixture: "rest", model: "downloading" }, t: 2000 }, pairs: PAIRS },
    { name: "down", mockup: "down", demo: full("model_down", 2500), pairs: PAIRS },
    { name: "muted", mockup: "muted", demo: full("microphone_modes", 1500), pairs: PAIRS },
    { name: "nomic", mockup: "nomic", demo: { demo: "edges", query: { fixture: "rest", mic: "none" }, t: 2000 }, pairs: PAIRS },
    { name: "voicefail", mockup: "voicefail", demo: { demo: "edges", query: { fixture: "rest", mic: "failed" }, t: 2000 }, pairs: PAIRS },
    { name: "ptt", mockup: "ptt", demo: full("microphone_modes", 4500), pairs: PAIRS },
  ],
};
