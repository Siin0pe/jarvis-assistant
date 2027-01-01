import { pair } from "../compare-rules.mjs";

const RECT = ["left", "top", "width", "height"];
const MAIN = ".backdrop .panel main";

const LEAD = pair("functions.lead", "#settings main .muted", `${MAIN} .lead`, [...RECT, "font-size", "color"]);
const ROW = pair("functions.row", "#settings main .fn", `${MAIN} li.item`, [...RECT, "background-color"]);
const NAME = pair(
  "functions.name",
  "#settings main .fn .disc-btn > span",
  `${MAIN} li.item .title`,
  // The mockup's span holds the help line too: no width or height to compare.
  ["left", "top", "font-size", "font-weight", "color"],
);
const SWITCH = pair(
  "functions.switch",
  "#settings main .fn .switch",
  `${MAIN} li.item input[role='switch']`,
  [...RECT, "background-color", "border-top-color"],
);
const ADD = pair(
  "functions.add",
  "#settings main .top .btn",
  `${MAIN} .add .button`,
  [...RECT, "font-size", "font-weight", "color"],
);
const TOOLS = pair("functions.tools", "#settings main .fn .tools", `${MAIN} .pane`, RECT);
const SECTION = pair("functions.connections", "#settings main h2.sec", `${MAIN} h2`, [...RECT, "font-size", "font-weight"]);
// The connection's line, the last of the page.
const CONNECTION = pair("functions.connection", "#settings main h2.sec + .row", `${MAIN} h2 + ul li.item`, RECT);
// Its words differ, and it sits against the right edge: no left to compare.
const STATE = pair(
  "functions.connection-state",
  "#settings main h2.sec + .row .state",
  `${MAIN} h2 + ul li.item .end .message`,
  ["top", "font-size", "color"],
);
const TOOL = pair("functions.tool", "#settings main .fn .tools .row", `${MAIN} .pane li.tool`, ["left", "top", "width"]);
const LEVEL = pair(
  "functions.level",
  "#settings main .fn .tools .seg .btn",
  `${MAIN} .pane .segmented button`,
  ["font-size", "font-weight", "color"],
);
const BASE = [LEAD, ROW, NAME, SWITCH, SECTION, CONNECTION, STATE, ADD];

export default {
  name: "settings-functions",
  states: [
    {
      name: "settings-fonctions",
      mockup: "settings-fonctions",
      demo: { demo: "settings_functions", t: 0 },
      pairs: BASE,
    },
    {
      name: "settings-fn-open",
      mockup: "settings-fn-open",
      // The third line, « Fichiers et écran », as the mockup's state opens it.
      demo: { demo: "settings_functions", t: 0, click: "li.item:nth-child(3) button.choose" },
      // What follows the open line sits as far down as its page is long.
      pairs: [LEAD, ROW, NAME, SWITCH, TOOLS, TOOL, LEVEL],
    },
  ],
};
