import { pair } from "../compare-rules.mjs";

const RECT = ["left", "top", "width", "height"];
const TYPE = ["font-size", "font-weight", "color"];

const CORNER = pair("corner.box", "#main .corner", ".fullscreen header .corner", RECT);
const ICON = pair("corner.icon", "#main .corner .ib .icon", ".fullscreen header .corner .action svg", [
  "width",
  "height",
  "color",
]);
const CLOCK = pair("clock.text", "#main .infos time", ".fullscreen header .clock .time", [...RECT, ...TYPE]);
const DATE = pair("date.text", "#main .infos time + p", ".fullscreen header .clock .date", [...RECT, "font-size", "color"]);
const LINE_FIRST = pair(
  "lines.first",
  "#main .infos .line:nth-child(3)",
  ".fullscreen header .home-lines .line:nth-child(1)",
  ["text", "right", "top", "height", "font-size", "color"],
);
const LINE_LAST = pair(
  "lines.last",
  "#main .infos .line:nth-child(4)",
  ".fullscreen header .home-lines .line:nth-child(2)",
  ["text", "right", "top", "height", "font-size", "color"],
);
const BASE = [CORNER, ICON, CLOCK, DATE];
const LINES = [LINE_FIRST, LINE_LAST];
// The app's words for a state differ from the mockup's: the anchored edge and
// the height, not the width.
const STATE = pair("model.line", "#main .infos .state", ".fullscreen header .end .model", ["right", "top", "height", ...TYPE]);
const MARK = pair("update.mark", "#main .corner .ib:first-child .dot", ".fullscreen header .corner .action:first-child .mark", [
  ...RECT,
  "background-color",
]);
const HELP = pair(
  "help.panel",
  "#main .keysbox",
  ".fullscreen header .corner .help",
  [...RECT, "background-color", "border-top-color"],
);

const full = (fixture, t) => ({ demo: "edges", query: { fixture }, t });

export default {
  name: "corners",
  states: [
    { name: "rest", mockup: "rest", demo: full("rest", 2000), pairs: [...BASE, ...LINES] },
    // Offline, the reminder's line alone is left.
    { name: "offline", mockup: "offline", demo: { demo: "edges", query: { fixture: "rest", net: "off" }, t: 2000 }, pairs: [...BASE, LINE_FIRST] },
    { name: "help", mockup: "help", demo: { ...full("rest", 2000), click: 'header .corner button[aria-label="Aide"]' }, pairs: [...BASE, HELP] },
    { name: "update", mockup: "update", demo: full("updates", 5000), pairs: [...BASE, MARK] },
    { name: "starting", mockup: "starting", demo: full("model_starting", 2000), pairs: [...BASE, STATE] },
    { name: "downloading", mockup: "downloading", demo: { demo: "edges", query: { fixture: "rest", model: "downloading" }, t: 2000 }, pairs: [...BASE, STATE] },
    { name: "down", mockup: "down", demo: full("model_down", 2500), pairs: [...BASE, STATE] },
  ],
};
