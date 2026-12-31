import { pair } from "../compare-rules.mjs";

const RECT = ["left", "top", "width", "height"];
const MAIN = ".backdrop .panel main";

const LEAD = pair("functions.lead", "#settings main .muted", `${MAIN} .lead`, [...RECT, "font-size", "color"]);
const ROW = pair("functions.row", "#settings main .fn", `${MAIN} .list li.item`, [...RECT, "background-color"]);
const NAME = pair(
  "functions.name",
  "#settings main .fn .disc-btn > span",
  `${MAIN} .list li.item .title`,
  // The mockup's span holds the help line too: no width or height to compare.
  ["left", "top", "font-size", "font-weight", "color"],
);
const SWITCH = pair(
  "functions.switch",
  "#settings main .fn .switch",
  `${MAIN} .list li.item input[role='switch']`,
  [...RECT, "background-color", "border-top-color"],
);
const ADD = pair(
  "functions.add",
  "#settings main .top .btn",
  `${MAIN} .list .add .button`,
  [...RECT, "font-size", "font-weight", "color"],
);
const TOOLS = pair("functions.tools", "#settings main .fn .tools", `${MAIN} .pane`, RECT);
const BASE = [LEAD, ROW, NAME, SWITCH, ADD];

export default {
  name: "settings-functions",
  states: [
    {
      name: "settings-fonctions",
      mockup: "settings-fonctions",
      demo: { demo: "settings_theme_functions", t: 0 },
      pairs: BASE,
    },
    { name: "settings-fn-open", mockup: "settings-fn-open", demo: null, pairs: [...BASE, TOOLS] },
  ],
};
