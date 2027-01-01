import { pair } from "../compare-rules.mjs";

// The mockup draws no window that adds a connection, and its approval card is
// `card.mjs`'s: this window is measured against the style of the mockup's
// windows, on « Mes notes ».
const WINDOW = "#panel";
const DIALOG = "dialog.window";
const TEXT = ["font-size", "font-weight", "color"];

export default {
  name: "connection",
  states: [
    {
      name: "settings-connect",
      mockup: "fn-notes",
      demo: { demo: "settings_connection", t: 2000 },
      pairs: [
        pair("connection.box", WINDOW, DIALOG, ["background-color"]),
        pair("connection.title", `${WINDOW} header h2`, `${DIALOG} h2`, TEXT),
        pair("connection.eyebrow", `${WINDOW} header .eyebrow`, `${DIALOG} header .eyebrow`, TEXT),
        pair("connection.value", `${WINDOW} #n-q`, `${DIALOG} input`, ["height", "font-size", "color", "background-color"]),
      ],
    },
    {
      name: "settings-connect-rights",
      mockup: "fn-notes",
      demo: { demo: "settings_connection_rights", t: 2000 },
      pairs: [
        pair("connection.primary", `${WINDOW} .btn[data-kind='primary']`, `${DIALOG} .foot .button.primary`, [
          "height",
          ...TEXT,
        ]),
      ],
    },
  ],
};
