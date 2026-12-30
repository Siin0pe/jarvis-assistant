import { pair } from "../compare-rules.mjs";

const ANCHOR = { mockup: "#panel .scroll", hud: { selector: "main", frame: "plugin" } };
const inFrame = (selector, extra = {}) => ({ selector, frame: "plugin", ...extra });

const PAGE = pair("page.box", "#panel .scroll", inFrame("main"), ["width", "height"]);
const FIELD = pair(
  "page.field",
  "#panel .scroll .field",
  inFrame(".field"),
  ["left", "top", "width", "height", "font-size", "color"],
  { anchor: ANCHOR },
);
const INPUT = pair(
  "page.input",
  "#panel .scroll .input",
  inFrame(".field input, .field textarea, .field select"),
  ["left", "top", "width", "height", "font-size", "color", "background-color"],
  { anchor: ANCHOR },
);
const PRIMARY = pair(
  "page.primary",
  "#panel .scroll .btn[data-kind='primary']",
  inFrame("button.primary"),
  ["left", "top", "width", "height", "font-size", "font-weight", "color"],
  { anchor: ANCHOR },
);
const PRIMARY_FILL = pair(
  "page.primary.fill",
  { selector: "#panel .scroll .btn[data-kind='primary']", pseudo: "::before" },
  inFrame("button.primary", { pseudo: "::before" }),
  ["background-color", "border-top-color"],
);
const FILES_PRIMARY = pair(
  "page.primary",
  "#panel .scroll .btn",
  inFrame("button.primary"),
  ["left", "top", "width", "height", "font-size", "font-weight", "color"],
  { anchor: ANCHOR },
);
const FILES_PRIMARY_FILL = pair(
  "page.primary.fill",
  { selector: "#panel .scroll .btn", pseudo: "::before" },
  inFrame("button.primary", { pseudo: "::before" }),
  ["background-color", "border-top-color"],
);
const ROW = pair(
  "page.row",
  "#panel .scroll .row",
  inFrame("li.item, li.change, li.card, li.deck-row"),
  ["left", "top", "width", "height", "font-size", "color"],
  { anchor: ANCHOR },
);
const FULL = [PAGE, FIELD, INPUT, PRIMARY, PRIMARY_FILL, ROW];

export default {
  name: "function-pages",
  states: [
    { name: "fn-fichiers", mockup: "fn-fichiers", demo: { demo: "files_window", t: 0 }, pairs: [PAGE, FILES_PRIMARY, FILES_PRIMARY_FILL, ROW] },
    { name: "fn-rappels", mockup: "fn-rappels", demo: { demo: "function_window", t: 0 }, pairs: FULL },
    { name: "fn-mails", mockup: "fn-mails", demo: { demo: "mail_templates_window", t: 0 }, pairs: FULL },
    { name: "fn-notes", mockup: "fn-notes", demo: { demo: "notes_window", t: 0 }, pairs: FULL },
    { name: "fn-revisions", mockup: "fn-revisions", demo: { demo: "function_window_study", t: 0 }, pairs: FULL },
  ],
};
