import { pair } from "../compare-rules.mjs";

const RECT = ["left", "top", "width", "height"];
const TEXT = ["font-size", "font-weight", "color"];

const PANEL = pair("journey.panel", "#journey .cols", ".journey", [...RECT, "background-color"]);
const RAIL = pair(
  "journey.rail",
  "#journey .cols nav",
  ".journey .rail",
  [...RECT, "background-color", "border-right-color", "border-right-width"],
);
const CONTENT = pair("journey.content", "#journey main", ".journey .content", RECT);
const STEP = pair("journey.step", "#journey nav li[aria-current='step']", ".journey .steps .step.current", [
  ...RECT,
  ...TEXT,
]);
const FIRST_STEP = pair("journey.step.first", "#journey nav li", ".journey .steps .step", [...RECT, "font-size", "color"]);
const TITLE = pair("journey.title", "#journey h1", ".journey .content h1", [...RECT, ...TEXT]);
const LEAD = pair("journey.lead", "#journey main > div > p", ".journey .content .column > p", [...RECT, "font-size", "color"]);
const ACTIONS = pair("journey.actions", "#journey main .acts", ".journey .foot .actions", RECT);
const PREVIOUS = pair(
  "journey.previous",
  "#journey main .acts .btn:first-child",
  ".journey .foot .actions button:first-child",
  [...RECT, ...TEXT],
);
const NEXT = pair(
  "journey.next",
  "#journey main .acts .btn:last-child",
  ".journey .foot .actions button:last-child",
  [...RECT, ...TEXT],
);
const BASE = [PANEL, RAIL, CONTENT, STEP, FIRST_STEP, TITLE, LEAD, ACTIONS, PREVIOUS, NEXT];
const NO_LEAD = [PANEL, RAIL, CONTENT, STEP, FIRST_STEP, TITLE, ACTIONS, PREVIOUS, NEXT];
const DOWNLOAD = pair(
  "journey.download",
  "#journey nav .dl",
  ".journey .rail .download",
  [...RECT, "border-top-color", "border-top-width"],
);

const STEPS = [
  ["folder", 0, 1600],
  ["welcome", 1, 1600],
  ["machine", 2, 1600],
  ["model", 3, 1600],
  ["voice", 4, 1600],
  ["microphone", 5, 1600],
  ["download", 6, 1600],
  ["ready", 7, 5000],
];

export default {
  name: "journey",
  states: STEPS.map(([step, index, t]) => ({
    name: `journey-${index}`,
    mockup: `journey-${index}`,
    demo: { demo: "journey", query: { step }, t },
    pairs: index === 2 ? [...NO_LEAD, DOWNLOAD] : index > 2 && index <= 5 ? [...BASE, DOWNLOAD] : BASE,
  })),
};
