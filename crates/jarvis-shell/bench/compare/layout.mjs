import { pair } from "../compare-rules.mjs";

const RECT = ["left", "top", "width", "height"];
const CORE = pair("core.box", "#main .core", ".fullscreen .screen > .core", RECT);
const CORNER = pair("corner.box", "#main .corner", ".fullscreen header .corner", RECT);
const BAR = pair("bar.box", "#main .funcs", ".fullscreen .side .bar", [...RECT, "background-color"]);
const ENTRY = pair("entry.box", "#main .bar", ".fullscreen footer .entry .composer", RECT);
const MIC = pair("mic.box", "#b-mic", ".fullscreen footer .microphone .toggle", RECT);
const SOUND = pair("sound.box", "#b-sound", ".fullscreen footer .voice-output button", RECT);
// A column's height follows its content: its anchored edges alone.
const COLUMN = ["left", "top", "width"];
const TALK = pair("talk.box", "#main .talk", ".fullscreen .bottom", RECT);
const ACTIVITY = pair("activity.box", "#activity", ".fullscreen .screen > .side.right", COLUMN);
const NOTICES = pair("notices.box", "#notices-main", ".fullscreen > .notices", COLUMN);
const CARD = pair("card.box", "#card-main", ".fullscreen > .approval", ["left", "width"]);
const MAIN = [CORE, CORNER, BAR, ENTRY, MIC, SOUND];
const WINDOW = pair("window.box", "#panel", "dialog.popup, .fullscreen .window > .window", RECT);

const full = (fixture, t) => ({ demo: "edges", query: { fixture }, t });

export default {
  name: "layout",
  states: [
    { name: "rest", mockup: "rest", demo: full("rest", 2000), pairs: MAIN },
    { name: "answer", mockup: "answer", demo: full("web_search", 4500), pairs: [...MAIN, TALK, ACTIVITY] },
    { name: "card", mockup: "card", demo: full("permission_command", 4000), pairs: [...MAIN, TALK, CARD] },
    { name: "notices", mockup: "notices", demo: { demo: "notices_fullscreen", t: 3300 }, pairs: [...MAIN, NOTICES] },
    { name: "fn-rappels", mockup: "fn-rappels", demo: { demo: "function_window", t: 0 }, pairs: [...MAIN, WINDOW] },
    { name: "office", mockup: "office", demo: null, pairs: [...MAIN, WINDOW] },
    {
      name: "bar-top",
      mockup: "bar-top",
      demo: { demo: "edges", query: { fixture: "rest", bar: "top" }, t: 2000 },
      pairs: MAIN,
    },
    {
      name: "bar-right",
      mockup: "bar-right",
      demo: { demo: "edges", query: { fixture: "rest", bar: "right" }, t: 2000 },
      pairs: MAIN,
    },
    {
      name: "minimal",
      mockup: "minimal",
      demo: { demo: "fullscreen", query: { fixture: "rest", minimal: "1" }, t: 2000 },
      pairs: [CORE, CORNER],
    },
  ],
};
