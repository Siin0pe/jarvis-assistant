import { pair } from "../compare-rules.mjs";

const RECT = ["left", "top", "width", "height"];

const PANEL = pair(
  "history.panel",
  "#history:not([hidden]) .cols",
  ".backdrop .panel",
  [...RECT, "background-color"],
);
const NAV = pair(
  "history.nav",
  "#history:not([hidden]) .cols nav",
  ".backdrop .panel > nav",
  [...RECT, "background-color", "border-right-color", "border-right-width"],
);
const MAIN = pair("history.main", "#history:not([hidden]) .cols main", ".backdrop .panel > main", RECT);
const BASE = [PANEL, NAV, MAIN];

const SEARCH = pair(
  "history.search",
  "#hist-q",
  ".backdrop .panel > nav input[type='search'], .backdrop .panel > nav input",
  [...RECT, "font-size", "color", "background-color"],
);
const CONVERSATION = pair(
  "history.conversation",
  "#hist-list .item",
  ".backdrop .panel > nav .conversation",
  [...RECT, "font-size", "color", "background-color"],
);
const TITLE = pair(
  "history.title",
  "#history main h1",
  ".backdrop .panel > main h1",
  [...RECT, "font-size", "font-weight", "color"],
);
const META = pair("history.meta", "#history main .meta", ".backdrop .panel > main .meta", [...RECT, "font-size", "color"]);
const RESUME = pair(
  "history.resume",
  "#history main .acts .btn[data-kind='primary']",
  ".backdrop .panel > main .buttons button:first-child",
  [...RECT, "font-size", "font-weight", "color"],
);
const DELETE = pair(
  "history.delete",
  "#history main .acts .btn[data-kind='danger']",
  ".backdrop .panel > main .buttons button:last-child",
  [...RECT, "font-size", "color"],
);
const FULL = [SEARCH, CONVERSATION, TITLE, META, RESUME, DELETE];

const CONFIRM_TEXT = pair(
  "history.confirm.text",
  "#history main .acts p",
  ".backdrop .panel > main .confirm p",
  [...RECT, "font-size", "color"],
);
const CONFIRM_BUTTON = pair(
  "history.confirm.button",
  "#history main .acts .btn[data-kind='danger']",
  ".backdrop .panel > main .confirm .buttons button:first-child",
  [...RECT, "font-size", "font-weight", "color"],
);
const EMPTY_TEXT = pair(
  "history.empty.text",
  "#history main .muted",
  ".backdrop .panel .note",
  [...RECT, "font-size", "color"],
);
const BROKEN_TEXT = pair(
  "history.broken.text",
  "#history main p.top",
  ".backdrop .panel .note",
  [...RECT, "font-size", "color"],
);
const RETRY = pair(
  "history.broken.retry",
  "#history main .btn",
  ".backdrop .panel .retry",
  [...RECT, "font-size", "color"],
);

export default {
  name: "history",
  states: [
    { name: "history", mockup: "history", demo: { demo: "history", t: 0 }, pairs: [...BASE, ...FULL] },
    {
      name: "history-delete",
      mockup: "history-delete",
      demo: { demo: "history_delete", t: 1500 },
      pairs: [...BASE, SEARCH, CONVERSATION, TITLE, META, CONFIRM_TEXT, CONFIRM_BUTTON],
    },
    { name: "history-empty", mockup: "history-empty", demo: { demo: "history_empty", t: 0 }, pairs: [...BASE, EMPTY_TEXT] },
    {
      name: "history-broken",
      mockup: "history-broken",
      demo: { demo: "history_unavailable", t: 0 },
      pairs: [...BASE, BROKEN_TEXT, RETRY],
    },
  ],
};
