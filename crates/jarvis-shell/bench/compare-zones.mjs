// The twenty zones of the HUD redesign, each in its own file so a screen
// ticket changes only its zone and its pairs.

import { checkZones } from "./compare-rules.mjs";
import { MOCKUP_STATES } from "./compare-mockup.mjs";

import answer from "./compare/answer.mjs";
import bar from "./compare/bar.mjs";
import card from "./compare/card.mjs";
import connection from "./compare/connection.mjs";
import core from "./compare/core.mjs";
import corners from "./compare/corners.mjs";
import functionPages from "./compare/function-pages.mjs";
import functionWindow from "./compare/function-window.mjs";
import history from "./compare/history.mjs";
import journey from "./compare/journey.mjs";
import layout from "./compare/layout.mjs";
import notices from "./compare/notices.mjs";
import orb from "./compare/orb.mjs";
import reader from "./compare/reader.mjs";
import results from "./compare/results.mjs";
import settingsColumns from "./compare/settings-columns.mjs";
import settingsFrame from "./compare/settings-frame.mjs";
import settingsFunctions from "./compare/settings-functions.mjs";
import settingsRows from "./compare/settings-rows.mjs";
import sides from "./compare/sides.mjs";

/** Every zone, in the project's order, checked before a browser starts. */
export const ZONES = checkZones(
  [
    layout,
    corners,
    bar,
    answer,
    sides,
    core,
    card,
    notices,
    functionWindow,
    functionPages,
    reader,
    results,
    orb,
    settingsFrame,
    settingsFunctions,
    connection,
    settingsRows,
    settingsColumns,
    history,
    journey,
  ],
  MOCKUP_STATES,
);
