import { pair } from "../compare-rules.mjs";

const RECT = ["left", "top", "width", "height"];
const MAIN = ".backdrop .panel main";

const ROW = pair("row.box", "#settings main .row", `${MAIN} .row`, [...RECT, "font-size", "color"]);
const LABEL = pair(
  "row.label",
  "#settings main .row > :first-child",
  `${MAIN} .row > :first-child`,
  [...RECT, "font-size", "font-weight", "color"],
);
const CONTROL = pair(
  "row.control",
  "#settings main .row > :last-child",
  `${MAIN} .row > :last-child > :last-child`,
  [...RECT, "font-size", "color"],
);
const ROWS = [ROW, LABEL, CONTROL];

const VERSION = pair("updates.version", "#settings main .muted", `${MAIN} .lead`, [...RECT, "font-size", "color"]);
const STATE = pair(
  "updates.state",
  "#settings main .row > :first-child",
  `${MAIN} .state-title, ${MAIN} .state-line`,
  [...RECT, "font-size", "font-weight", "color"],
);
const CHECK = pair(
  "updates.check",
  "#settings main .row .btn",
  `${MAIN} .check .button`,
  [...RECT, "font-size", "font-weight", "color"],
);
const AUTO = pair(
  "updates.auto",
  "#settings main .row .switch",
  `${MAIN} .options input[type='checkbox']`,
  [...RECT, "background-color"],
);

export default {
  name: "settings-rows",
  states: [
    { name: "settings-general", mockup: "settings-general", demo: { demo: "settings_theme", t: 0 }, pairs: ROWS },
    { name: "settings-affichage", mockup: "settings-affichage", demo: { demo: "settings_display", t: 0 }, pairs: ROWS },
    {
      name: "settings-maj",
      mockup: "settings-maj",
      demo: { demo: "settings_theme_updates", t: 0 },
      pairs: [VERSION, STATE, CHECK, AUTO],
    },
    {
      name: "settings-confidentialite",
      mockup: "settings-confidentialite",
      demo: { demo: "settings_privacy", t: 0 },
      pairs: ROWS,
    },
  ],
};
