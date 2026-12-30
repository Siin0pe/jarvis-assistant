import { pair } from "../compare-rules.mjs";

const RECT = ["left", "top", "width", "height"];

function noticePairs(mockRoot, hudRoot, anchor, item = ".notice") {
  const extra = anchor === undefined ? {} : { anchor };
  const mockItem = typeof item === "string" ? item : item.mockup;
  const hudItem = typeof item === "string" ? item : item.hud;
  return [
    pair("notices.box", mockRoot, hudRoot, RECT, extra),
    pair(
      "notice.item",
      `${mockRoot} ${mockItem}`,
      `${hudRoot} ${hudItem}`,
      [...RECT, "background-color", "border-left-color", "border-left-width", "border-top-color"],
      extra,
    ),
    pair(
      "notice.text",
      `${mockRoot} ${mockItem} p`,
      `${hudRoot} ${hudItem} .text`,
      ["font-size", "color"],
      extra,
    ),
    pair(
      "notice.dismiss",
      `${mockRoot} ${mockItem} .ib`,
      `${hudRoot} ${hudItem} .dismiss`,
      [...RECT, "font-size", "color"],
      extra,
    ),
  ];
}

const full = (fixture, t) => ({ demo: "edges", query: { fixture }, t });

export default {
  name: "notices",
  states: [
    {
      name: "reminder",
      mockup: "reminder",
      demo: { demo: "notices_fullscreen", t: 600 },
      pairs: noticePairs("#notices-main", ".fullscreen .notices .notices"),
    },
    {
      name: "update",
      mockup: "update",
      demo: full("updates", 5000),
      pairs: [
        ...noticePairs("#notices-main", ".fullscreen .notices .notices"),
        pair(
          "update.action",
          "#notices-main .notice .acts .btn",
          ".fullscreen .notices .notice.update .actions .button",
          [...RECT, "font-size", "font-weight", "color"],
        ),
      ],
    },
    {
      name: "notices",
      mockup: "notices",
      demo: { demo: "notices_fullscreen", t: 3300 },
      pairs: [
        ...noticePairs("#notices-main", ".fullscreen .notices .notices", undefined, {
          mockup: ".notice[data-tone='error']",
          hud: ".notice.error",
        }),
        pair(
          "notice.level",
          "#notices-main .notice[data-tone='error'] .eyebrow",
          ".fullscreen .notices .notice.error .level",
          ["font-size", "font-weight", "color", "text"],
        ),
      ],
    },
    {
      name: "orb-notices",
      mockup: "orb-notices",
      demo: { demo: "reduced_notices", t: 3300 },
      pairs: noticePairs(
        "#notices-orb",
        ".orb-window .notices",
        { mockup: ".orbbtn", hud: ".orb-window .orb" },
        { mockup: ".notice[data-tone='error']", hud: ".notice.error" },
      ),
    },
  ],
};
