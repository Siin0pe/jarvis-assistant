import { pair } from "../compare-rules.mjs";

const RECT = ["left", "top", "width", "height"];
const TEXT = ["font-size", "font-weight", "color"];
const MAIN = ".backdrop .panel main";
const FIRST = `${MAIN} .columns > :first-child`;
const SECOND = `${MAIN} .columns > :last-child`;

const COLUMNS = pair("columns.box", "#settings main .two", `${MAIN} .columns`, RECT);
const COLUMN_LEFT = pair("columns.left", "#settings main .two > div:first-child", FIRST, RECT);
const COLUMN_RIGHT = pair("columns.right", "#settings main .two > div:last-child", SECOND, RECT);
const HEADING_LEFT = pair("columns.heading.left", "#settings main .two > div:first-child h1", `${FIRST} h2`, [...RECT, ...TEXT]);
const HEADING_RIGHT = pair("columns.heading.right", "#settings main .two > div:last-child h2", `${SECOND} h2`, [...RECT, ...TEXT]);
const BASE = [COLUMNS, COLUMN_LEFT, COLUMN_RIGHT, HEADING_LEFT, HEADING_RIGHT];

const MODEL_CARD = pair(
  "model.card",
  "#settings main .two > div:first-child .radio",
  `${FIRST} .choice .card`,
  [...RECT, "background-color", "font-size", "color"],
);
const MODEL_ROW = pair(
  "model.row",
  "#settings main .two > div:first-child .row",
  `${FIRST} .context-size`,
  [...RECT, "font-size", "color"],
);
const VOICE_ROW = pair("voice.row", "#settings main .two > div:last-child .row", `${SECOND} .row`, [...RECT, "font-size", "color"]);

const SHORTCUT = pair(
  "listening.command",
  "#settings main .two > div:first-child .row",
  `${FIRST} .command`,
  [...RECT, "font-size", "color"],
);
const MEMORY_ROW = pair(
  "memory.item",
  // Past the switch row: a stored memory is the row that can be forgotten.
  '#settings main .two > div:last-child .row:has([data-act="mem-del"])',
  `${SECOND} li.item`,
  [...RECT, "font-size", "color"],
);

export default {
  name: "settings-columns",
  states: [
    {
      name: "settings-modele",
      mockup: "settings-modele",
      demo: { demo: "settings", t: 0 },
      pairs: [...BASE, MODEL_CARD, MODEL_ROW, VOICE_ROW],
    },
    {
      name: "settings-ecoute",
      mockup: "settings-ecoute",
      demo: { demo: "settings_listening", t: 0 },
      pairs: [...BASE, SHORTCUT, MEMORY_ROW],
    },
  ],
};
