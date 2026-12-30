import { pair } from "../compare-rules.mjs";

const RECT = ["left", "top", "width", "height"];
const TEXT = ["font-size", "font-weight", "color"];

const SUGGESTIONS = pair("suggestions.box", "#main .sugg", ".fullscreen .bottom .suggestions", RECT);
const SUGGESTION = pair(
  "suggestions.item",
  "#main .sugg .btn",
  ".fullscreen .bottom .suggestions .button",
  // The labels differ, so their width and left edge do too.
  ["top", "height", "font-size", "font-weight", "color"],
);
const REQUEST = pair("request.box", "#main .req", ".fullscreen .bottom .conversation .request", [...RECT, "font-size", "color"]);
const ANSWER_BOX = pair("answer.box", "#main .ans", ".fullscreen .bottom .conversation .answer", RECT);
const ANSWER_TEXT = pair(
  "answer.text",
  "#main .ans",
  ".fullscreen .bottom .conversation .answer .text-answer",
  TEXT,
);
const ANSWER = [REQUEST, ANSWER_BOX, ANSWER_TEXT];
const THINKING = [REQUEST];
const ENDING = pair(
  "after.ending",
  "#main .after .state",
  ".fullscreen .bottom .conversation .ending",
  ["font-size", "color", "text"],
);
const AFTER_LINK = pair("after.link", "#main .after .btn", ".fullscreen .bottom .button", [...RECT, ...TEXT]);

const full = (fixture, t, more = {}) => ({ demo: "edges", query: { fixture, ...more }, t });

export default {
  name: "answer",
  states: [
    { name: "rest", mockup: "rest", demo: full("rest", 2000), pairs: [SUGGESTIONS, SUGGESTION] },
    { name: "live", mockup: "live", demo: full("live_transcript", 1500), pairs: [REQUEST] },
    { name: "thinking", mockup: "thinking", demo: full("activity_turn", 1500), pairs: THINKING },
    { name: "speaking", mockup: "speaking", demo: full("speaking", 2000), pairs: ANSWER },
    { name: "answer", mockup: "answer", demo: full("answer_stream", 3030), pairs: ANSWER },
    { name: "long", mockup: "long", demo: full("long_answer", 9000), pairs: ANSWER },
    { name: "failed", mockup: "failed", demo: full("failed_turn", 1500), pairs: [REQUEST, ENDING] },
    { name: "offline", mockup: "offline", demo: null, pairs: [SUGGESTIONS, SUGGESTION] },
    { name: "file-change", mockup: "file-change", demo: null, pairs: [AFTER_LINK] },
    { name: "down", mockup: "down", demo: full("model_down", 2500), pairs: [AFTER_LINK] },
  ],
};
