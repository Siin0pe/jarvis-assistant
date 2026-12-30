import { pair } from "../compare-rules.mjs";

const RECT = ["left", "top", "width", "height"];
const CORE = pair("core.box", "#main .core", ".fullscreen .stage .screen > .core", RECT);
const CORNER = pair("corner.box", "#main .corner", ".fullscreen header .corner", RECT);
const BAR = pair("bar.box", "#main .funcs", ".fullscreen .side .bar", [...RECT, "background-color"]);
const ENTRY = pair("entry.box", "#main .bar", ".fullscreen footer .entry .composer", RECT);
const MIC = pair("mic.box", "#b-mic", ".fullscreen footer .microphone .toggle", RECT);
const SOUND = pair("sound.box", "#b-sound", ".fullscreen footer .voice-output button", RECT);
const MAIN = [CORE, CORNER, BAR, ENTRY, MIC, SOUND];
const WINDOW = pair("window.box", "#panel", "dialog.popup, .fullscreen .window > .window", RECT);

const full = (fixture, t) => ({ demo: "edges", query: { fixture }, t });

export default {
  name: "layout",
  states: [
    { name: "rest", mockup: "rest", demo: full("rest", 2000), pairs: MAIN },
    { name: "answer", mockup: "answer", demo: full("answer_stream", 3030), pairs: MAIN },
    { name: "card", mockup: "card", demo: full("permission_command", 4000), pairs: MAIN },
    { name: "notices", mockup: "notices", demo: { demo: "notices_fullscreen", t: 3300 }, pairs: MAIN },
    { name: "fn-rappels", mockup: "fn-rappels", demo: { demo: "function_window", t: 0 }, pairs: [...MAIN, WINDOW] },
    { name: "office", mockup: "office", demo: null, pairs: [...MAIN, WINDOW] },
    {
      name: "bar-top",
      mockup: "bar-top",
      demo: { demo: "edges", query: { fixture: "activity_turn", bar: "top" }, t: 3000 },
      pairs: MAIN,
    },
    {
      name: "bar-right",
      mockup: "bar-right",
      demo: { demo: "edges", query: { fixture: "activity_turn", bar: "right" }, t: 3000 },
      pairs: MAIN,
    },
    {
      name: "minimal",
      mockup: "minimal",
      demo: { demo: "fullscreen", query: { fixture: "answer_stream", minimal: "1" }, t: 3030 },
      pairs: [CORE, CORNER],
    },
  ],
};
