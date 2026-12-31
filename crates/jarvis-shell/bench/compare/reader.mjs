import { pair } from "../compare-rules.mjs";

const RECT = ["left", "top", "width", "height"];
const TEXT = ["font-size", "font-weight", "color"];

const BOX = pair("reader.box", "#modal .win", "dialog.popup", RECT);
const TITLE = pair("reader.title", "#modal .title", "dialog.popup .heading h2", [...RECT, ...TEXT]);
const PROSE = pair("reader.answer", "#modal .prose", "dialog.popup .whole", [...RECT, "font-size", "color"]);
const ASIDE = pair("reader.aside", "#modal .split > div:last-child", "dialog.popup .aside", [
  ...RECT,
  "background-color",
]);
const SOURCE = pair("reader.source", "#modal .split li.row", "dialog.popup .sources li", [...RECT, "font-size", "color"]);
const CLOSE = pair("reader.close", "#modal .split .ib", "dialog.popup .aside .close", [...RECT, "font-size", "color"]);

// The veil behind a centred window.
const VEIL = pair(
  "reader.voile",
  "#modal",
  { selector: "dialog.popup", pseudo: "::backdrop" },
  ["background-color"],
);

const ANSWER_BOX = pair("reader.box", "#modal .win", "dialog.popup", RECT);
const ANSWER_PROSE = pair("reader.answer", "#modal .prose", "dialog.popup .body .whole", [...RECT, "font-size", "color"]);
const ANSWER_CLOSE = pair("reader.close", "#modal .ib", "dialog.popup header .close", [...RECT, "font-size", "color"]);

export default {
  name: "reader",
  states: [
    {
      name: "sources-popup",
      mockup: "sources-popup",
      demo: { demo: "fullscreen", query: { fixture: "activity_turn" }, t: 20000, click: ".see-sources" },
      pairs: [VEIL, BOX, TITLE, PROSE, ASIDE, SOURCE, CLOSE],
    },
    {
      name: "answer-popup",
      mockup: "answer-popup",
      demo: { demo: "fullscreen", query: { fixture: "long_answer" }, t: 20000, click: ".openable" },
      pairs: [VEIL, ANSWER_BOX, TITLE, ANSWER_PROSE, ANSWER_CLOSE],
    },
  ],
};
