import { pair } from "../compare-rules.mjs";

const RECT = ["left", "top", "width", "height"];
const TEXT = ["font-size", "font-weight", "color"];
const CARD = "#card-settings:not([hidden])";
const DIALOG = "dialog.window";

const PAIRS = [
  pair("connection.box", CARD, DIALOG, [...RECT, "background-color"]),
  pair("connection.title", `${CARD} .title`, `${DIALOG} h2`, [...RECT, ...TEXT]),
  pair(
    "connection.value",
    `${CARD} .value`,
    `${DIALOG} input[role='combobox'], ${DIALOG} input`,
    [...RECT, "font-size", "color", "background-color"],
  ),
  pair(
    "connection.primary",
    `${CARD} .acts .btn[data-kind='primary']`,
    `${DIALOG} .content > div:last-child .button:first-child`,
    [...RECT, ...TEXT],
  ),
  pair(
    "connection.secondary",
    `${CARD} .acts .btn:not([data-kind='primary'])`,
    `${DIALOG} .content > div:last-child .button:last-child`,
    [...RECT, ...TEXT],
  ),
];

export default {
  name: "connection",
  states: [
    {
      name: "settings-connect",
      mockup: "settings-connect",
      demo: { demo: "settings_connection", t: 2000 },
      pairs: PAIRS,
    },
  ],
};
