import { pair } from "../compare-rules.mjs";

const RECT = ["left", "top", "width", "height"];
const PAGE = "#settings:not([hidden]) .cols, #history:not([hidden]) .cols";
const NAV = "#settings:not([hidden]) nav, #history:not([hidden]) nav";
const MAIN = "#settings:not([hidden]) main, #history:not([hidden]) main";

const PANEL = pair("frame.panel", PAGE, ".backdrop .panel", [...RECT, "background-color"]);
const SIDE = pair("frame.nav", NAV, ".backdrop .panel > nav", [
  ...RECT,
  "background-color",
  "border-right-color",
  "border-right-width",
]);
const CONTENT = pair("frame.main", MAIN, ".backdrop .panel > main", RECT);
const BACK = pair(
  "frame.back",
  "#settings:not([hidden]) nav > .link, #history:not([hidden]) nav > .link",
  ".backdrop .panel > nav .back",
  [...RECT, "font-size", "font-weight", "color"],
);
const ENTRY = pair(
  "frame.entry",
  "#settings:not([hidden]) nav .item, #history:not([hidden]) nav .item",
  ".backdrop .panel > nav .side-entry",
  [...RECT, "font-size", "font-weight", "color", "background-color"],
);
const BASE = [PANEL, SIDE, CONTENT, BACK, ENTRY];
const NOTICE = pair(
  "frame.notice",
  "#settings-wait",
  ".waiting .bottom .notices .notice",
  [...RECT, "background-color", "border-left-color", "border-left-width"],
);

export default {
  name: "settings-frame",
  states: [
    { name: "settings-general", mockup: "settings-general", demo: { demo: "settings_theme", t: 0 }, pairs: BASE },
    {
      name: "settings-notice",
      mockup: "settings-notice",
      demo: { demo: "settings_notice", t: 500 },
      pairs: [...BASE, NOTICE],
    },
    {
      name: "settings-connect",
      mockup: "settings-connect",
      demo: { demo: "settings_connection", t: 2000 },
      pairs: BASE,
    },
    { name: "history", mockup: "history", demo: { demo: "history", t: 0 }, pairs: BASE },
  ],
};
