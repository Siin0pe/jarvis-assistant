import { pair } from "../compare-rules.mjs";

const RECT = ["left", "top", "width", "height"];
const TITLE = ["font-size", "font-weight", "color"];

const BAR = pair("bar.box", "#main .funcs", ".fullscreen .side .bar", [...RECT, "background-color"]);
const BAR_ICON = pair("bar.icon", "#main .funcs .ib", ".fullscreen .side .bar .action", [...RECT, "color"]);
const ACTIVITY = pair("activity.box", "#activity", ".fullscreen .stage .screen .side.right > .panel", [
  ...RECT,
  "background-color",
]);
const ACTIVITY_TITLE = pair("activity.title", "#activity .eyebrow", ".fullscreen .stage .screen .side.right .panel .title", [
  ...RECT,
  ...TITLE,
]);
const SOURCES = pair("sources.box", "#sources", ".fullscreen .stage .screen .side.left > .panel", [
  ...RECT,
  "background-color",
]);
const SOURCES_TITLE = pair("sources.title", "#sources .eyebrow", ".fullscreen .stage .screen .side.left .panel .title", [
  ...RECT,
  ...TITLE,
]);
const BASE = [BAR, BAR_ICON];
const ACTIVITY_PAIRS = [ACTIVITY, ACTIVITY_TITLE];
const SOURCES_PAIRS = [SOURCES, SOURCES_TITLE];

const full = (fixture, t) => ({ demo: "edges", query: { fixture }, t });
const edges = (fixture, bar, t) => ({ demo: "edges", query: { fixture, bar }, t });

export default {
  name: "sides",
  states: [
    {
      name: "activity",
      mockup: "activity",
      demo: edges("activity_turn", "left", 3000),
      pairs: [...BASE, ...ACTIVITY_PAIRS, ...SOURCES_PAIRS],
    },
    {
      name: "answer",
      mockup: "answer",
      demo: full("activity_turn", 11000),
      pairs: [...BASE, ...ACTIVITY_PAIRS, ...SOURCES_PAIRS],
    },
    {
      name: "card",
      mockup: "card",
      demo: full("permission_command", 4000),
      pairs: [...BASE, ...ACTIVITY_PAIRS],
    },
    {
      name: "bar-top",
      mockup: "bar-top",
      demo: edges("activity_turn", "top", 3000),
      pairs: BASE,
    },
    {
      name: "bar-right",
      mockup: "bar-right",
      demo: edges("activity_turn", "right", 3000),
      pairs: BASE,
    },
    {
      name: "fn-rappels",
      mockup: "fn-rappels",
      demo: { demo: "function_window", t: 0 },
      pairs: BASE,
    },
  ],
};
