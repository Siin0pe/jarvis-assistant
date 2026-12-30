import { pair } from "../compare-rules.mjs";

const RECT = ["left", "top", "width", "height"];
const TEXT = ["font-size", "font-weight", "color"];

const BOX = pair("reader.box", "#modal .win", "dialog.popup", RECT);
const TITLE = pair("reader.title", "#modal .title", "dialog.popup .heading h2", [...RECT, ...TEXT]);
const PROSE = pair("reader.answer", "#modal .prose", "dialog.popup .answer", [...RECT, "font-size", "color"]);
const ASIDE = pair("reader.aside", "#modal .split > div:last-child", "dialog.popup .aside", [
  ...RECT,
  "background-color",
]);
const SOURCE = pair("reader.source", "#modal .split li.row", "dialog.popup .sources li", [...RECT, "font-size", "color"]);
const CLOSE = pair("reader.close", "#modal .split .ib", "dialog.popup .aside .close", [...RECT, "font-size", "color"]);

const ANSWER_BOX = pair("reader.box", "#modal .win", "dialog.popup", RECT);
const ANSWER_PROSE = pair("reader.answer", "#modal .prose", "dialog.popup .body .whole", [...RECT, "font-size", "color"]);
const ANSWER_CLOSE = pair("reader.close", "#modal .ib", "dialog.popup header .close", [...RECT, "font-size", "color"]);

export default {
  name: "reader",
  states: [
    {
      name: "sources-popup",
      mockup: "sources-popup",
      demo: { demo: "popup_web", t: 2600 },
      pairs: [BOX, TITLE, PROSE, ASIDE, SOURCE, CLOSE],
    },
    {
      name: "answer-popup",
      mockup: "answer-popup",
      demo: null,
      pairs: [ANSWER_BOX, TITLE, ANSWER_PROSE, ANSWER_CLOSE],
    },
  ],
};
