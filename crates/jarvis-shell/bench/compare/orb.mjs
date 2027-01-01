import { pair } from "../compare-rules.mjs";

const RECT = ["left", "top", "width", "height"];
const ANCHOR = { mockup: ".orbbtn", hud: ".orb-window .orb" };
// Where the orb sits belongs to the demo page: only its size is compared.
const ORB = pair("orb.box", "#orb .orbbtn", ".orb-window .orb", ["width", "height"]);

const CARD = pair("orb.card", "#card-orb:not([hidden])", ".orb-window .card[data-approval-card]", ["right", "bottom", "width"], {
  anchor: ANCHOR,
});
const REPLY = pair(
  "orb.reply",
  "#bubble .bubble",
  ".orb-window .reply",
  ["right", "bottom", "width", "background-color", "border-left-color", "border-left-width", "border-top-color"],
  { anchor: ANCHOR },
);
const REPLY_TEXT = pair(
  "orb.reply.text",
  "#bubble .bubble p",
  ".orb-window .reply .answer",
  ["font-size", "color"],
  { anchor: ANCHOR },
);
const PILL = pair(
  "orb.pill",
  "#pill .pill",
  ".orb-window .pill",
  ["right", "top", "height", "background-color", "border-top-color", "font-size", "color"],
  { anchor: ANCHOR },
);
const NOTICES = pair("orb.notices", "#notices-orb", ".orb-window .notices", ["right", "bottom", "width"], { anchor: ANCHOR });
const NOTICE = pair(
  "orb.notice",
  "#notices-orb .notice[data-tone='error']",
  ".orb-window .notices .notice.error",
  ["right", "width", "background-color", "border-left-color", "border-left-width"],
  { anchor: ANCHOR },
);
const MENU = pair(
  "orb.menu",
  "#orbmenu .menu",
  ".orb-window .menu",
  [...RECT, "background-color", "border-top-color"],
  { anchor: ANCHOR },
);
const MENU_ITEM = pair(
  "orb.menu.item",
  "#orbmenu .menu .item",
  ".orb-window .menu button",
  [...RECT, "font-size", "color"],
  { anchor: ANCHOR },
);

export default {
  name: "orb",
  states: [
    { name: "orb", mockup: "orb", demo: { demo: "reduced_orb", t: 1000 }, pairs: [ORB] },
    { name: "orb-menu", mockup: "orb-menu", demo: { demo: "reduced_menu", t: 2000 }, pairs: [ORB, MENU, MENU_ITEM] },
    { name: "orb-card", mockup: "orb-card", demo: { demo: "card_orb", t: 4000 }, pairs: [ORB, CARD, PILL] },
    { name: "orb-answer", mockup: "orb-answer", demo: { demo: "reduced_answer", t: 3030 }, pairs: [ORB, REPLY, REPLY_TEXT, PILL] },
    { name: "orb-notices", mockup: "orb-notices", demo: { demo: "reduced_notices", t: 3300 }, pairs: [ORB, NOTICES, NOTICE] },
  ],
};
