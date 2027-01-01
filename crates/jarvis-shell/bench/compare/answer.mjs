import { pair } from "../compare-rules.mjs";

const RECT = ["left", "top", "width", "height"];
const TEXT = ["font-size", "font-weight", "color"];

// The labels differ, so the row's width and left edge do too.
const SUGGESTIONS = pair("suggestions.box", "#main .sugg", ".fullscreen .bottom .suggestions", ["top", "height"]);
const SUGGESTION = pair(
  "suggestions.item",
  "#main .sugg .btn",
  ".fullscreen .bottom .suggestions .button",
  // The labels differ, so their width and left edge do too.
  ["top", "height", "font-size", "font-weight", "color"],
);
// The demos' words differ from the mockup's but for the long answer, so only
// its boxes have the same width and left edge.
const request = (properties) =>
  pair("request.box", "#main .req", ".fullscreen .bottom .conversation .request", properties);
const REQUEST = request(["top", "height", "font-size", "color"]);
const answerBox = (properties) =>
  pair("answer.box", "#main .ans", ".fullscreen .bottom .conversation .answer", properties);
const ANSWER_TEXT = pair(
  "answer.text",
  "#main .ans",
  ".fullscreen .bottom .conversation .answer .text-answer",
  TEXT,
);
const ANSWER = [REQUEST, answerBox(["top", "height"]), ANSWER_TEXT];
const LONG = [request([...RECT, "font-size", "color"]), answerBox(RECT), ANSWER_TEXT];
const THINKING = [REQUEST];
const ENDING = pair(
  "after.ending",
  "#main .after .state",
  ".fullscreen .bottom .conversation .ending",
  ["font-size", "color", "text"],
);
const AFTER_LINK = pair("after.link", "#main .after .btn", ".fullscreen .bottom .button", [...RECT, ...TEXT]);
const READ_ALL = pair("after.read-all", "#main .after .btn", ".fullscreen .bottom .links .button", [...RECT, ...TEXT]);

const full = (fixture, t, more = {}) => ({ demo: "edges", query: { fixture, ...more }, t });

export default {
  name: "answer",
  states: [
    { name: "rest", mockup: "rest", demo: full("rest", 2000), pairs: [SUGGESTIONS, SUGGESTION] },
    { name: "live", mockup: "live", demo: full("live_transcript", 1500), pairs: [REQUEST] },
    { name: "thinking", mockup: "thinking", demo: full("activity_turn", 1500), pairs: THINKING },
    // The activity turn's answer is the mockup's: read aloud, then done.
    { name: "speaking", mockup: "speaking", demo: full("activity_turn", 10700), pairs: ANSWER },
    { name: "answer", mockup: "answer", demo: full("activity_turn", 14000), pairs: ANSWER },
    { name: "long", mockup: "long", demo: full("long_answer", 9000), pairs: [...LONG, READ_ALL] },
    { name: "failed", mockup: "failed", demo: full("failed_turn", 1500), pairs: [REQUEST, ENDING] },
    { name: "offline", mockup: "offline", demo: full("rest", 2000, { net: "off" }), pairs: [SUGGESTIONS, SUGGESTION] },
    { name: "file-change", mockup: "file-change", demo: null, pairs: [AFTER_LINK] },
    { name: "down", mockup: "down", demo: full("model_down", 2500), pairs: [AFTER_LINK] },
  ],
};
