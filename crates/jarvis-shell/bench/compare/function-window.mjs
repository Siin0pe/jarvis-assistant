import { pair } from "../compare-rules.mjs";

const RECT = ["left", "top", "width", "height"];
const WINDOW = ".fullscreen .window > .window";
const ANCHOR = { mockup: "#main .funcs", hud: ".fullscreen .side .bar" };

const PAIRS = [
  pair("window.box", "#panel", WINDOW, RECT, { anchor: ANCHOR }),
  pair(
    "window.title",
    "#panel header .title",
    `${WINDOW} header .title`,
    [...RECT, "font-size", "font-weight", "color", "font-family"],
  ),
  pair("window.close", "#panel header .ib", `${WINDOW} header .close`, [...RECT, "color"]),
  pair("window.page", "#panel .scroll", `${WINDOW} .page`, ["width", "height"]),
];

export default {
  name: "function-window",
  states: [
    { name: "fn-rappels", mockup: "fn-rappels", demo: { demo: "function_window", t: 0 }, pairs: PAIRS },
    { name: "fn-notes", mockup: "fn-notes", demo: { demo: "notes_window", t: 0 }, pairs: PAIRS },
    { name: "bar-top", mockup: "bar-top-fn", demo: { demo: "function_window_top", t: 0 }, pairs: PAIRS },
    { name: "bar-right", mockup: "bar-right-fn", demo: { demo: "function_window_right", t: 0 }, pairs: PAIRS },
  ],
};
