import { pair } from "../compare-rules.mjs";

const RECT = ["left", "top", "width", "height"];
const CARD = ".card[data-approval-card]";

/**
 * The properties of one approval card, on the given mockup slot and HUD card.
 * A relative anchor keeps a card near the orb or in the settings beside its
 * reference, rather than at a fixed spot of the demo page.
 */
function cardPairs(card, anchor) {
  const extra = anchor === undefined ? {} : { anchor };
  const pairs = [
    pair("card.box", card, CARD, RECT, extra),
    pair(
      "card.frame",
      { selector: card, pseudo: "::before" },
      { selector: CARD, pseudo: "::before" },
      ["background-color"],
      extra,
    ),
    pair(
      "card.ground",
      { selector: card, pseudo: "::after" },
      { selector: CARD, pseudo: "::after" },
      ["background-color"],
      extra,
    ),
    pair(
      "card.kicker",
      `${card} .eyebrow`,
      `${CARD} .kicker`,
      [...RECT, "font-size", "font-weight", "color", "text"],
      extra,
    ),
    pair("card.title", `${card} .title`, `${CARD} .calls h2`, [...RECT, "font-size", "font-weight", "color"], extra),
    pair(
      "card.primary",
      `${card} .acts .btn[data-kind="primary"]`,
      `${CARD} .answers button:first-child`,
      [...RECT, "font-size", "font-weight", "color"],
      extra,
    ),
    pair(
      "card.primary.fill",
      { selector: `${card} .acts .btn[data-kind="primary"]`, pseudo: "::before" },
      { selector: `${CARD} .answers button:first-child`, pseudo: "::before" },
      ["background-color", "border-top-color"],
      extra,
    ),
    pair(
      "card.secondary",
      `${card} .acts .btn:not([data-kind="primary"])`,
      `${CARD} .answers button:nth-child(2)`,
      [...RECT, "font-size", "font-weight", "color"],
      extra,
    ),
  ];
  return pairs;
}

const full = (fixture, t) => ({ demo: "edges", query: { fixture }, t });

export default {
  name: "card",
  states: [
    {
      name: "card",
      mockup: "card",
      demo: full("permission_command", 4000),
      pairs: cardPairs("#card-main:not([hidden])"),
    },
    {
      name: "card-outside",
      mockup: "card-outside",
      demo: full("permission_untrusted", 4000),
      pairs: [
        ...cardPairs("#card-main:not([hidden])"),
        pair(
          "card.warning",
          "#card-main:not([hidden]) .help[data-tone]",
          ".card[data-approval-card] .untrusted",
          ["font-size", "color"],
        ),
      ],
    },
    {
      name: "card-risky",
      mockup: "card-risky",
      demo: full("permission_ask", 2000),
      pairs: cardPairs("#card-main:not([hidden])"),
    },
    {
      name: "orb-card",
      mockup: "orb-card",
      demo: { demo: "card_orb", t: 4000 },
      pairs: cardPairs("#card-orb:not([hidden])", { mockup: ".orbbtn", hud: ".orb-window .orb" }),
    },
    {
      name: "settings-connect",
      mockup: "settings-connect",
      demo: { demo: "settings_waiting", t: 500 },
      pairs: cardPairs("#card-settings:not([hidden])", { mockup: "#settings", hud: ".backdrop" }),
    },
  ],
};
