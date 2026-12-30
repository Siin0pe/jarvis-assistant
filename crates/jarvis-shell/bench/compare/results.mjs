import { pair } from "../compare-rules.mjs";

const RECT = ["left", "top", "width", "height"];
const TEXT = ["font-size", "font-weight", "color"];

const FILE_PAIRS = [
  pair("result.box", "#panel", "dialog.popup", RECT),
  pair("result.title", "#panel h2.title", "dialog.popup .heading h2", [...RECT, ...TEXT]),
  pair("result.diff", "#panel .diff", "dialog.popup .diff", [...RECT, "font-size", "color", "background-color"]),
  pair(
    "result.primary",
    "#panel .foot .btn[data-kind='primary']",
    "dialog.popup .actions button:first-child",
    [...RECT, ...TEXT],
  ),
];

const OFFICE_PAIRS = [
  pair("result.box", "#panel", "dialog.popup", RECT),
  pair("result.title", "#panel h2.title", "dialog.popup .heading h2", [...RECT, ...TEXT]),
  pair("result.row", "#panel .row", "dialog.popup .body ol li", [...RECT, "font-size", "color"]),
  pair("result.slide", "#panel .slide", "dialog.popup .body img", RECT),
  pair(
    "result.primary",
    "#panel .foot .btn[data-kind='primary']",
    "dialog.popup .actions button:first-child",
    [...RECT, ...TEXT],
  ),
];

export default {
  name: "results",
  states: [
    { name: "file-change", mockup: "file-change", demo: null, pairs: FILE_PAIRS },
    { name: "office", mockup: "office", demo: null, pairs: OFFICE_PAIRS },
  ],
};
