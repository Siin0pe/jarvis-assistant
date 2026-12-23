// Every text the HUD shows, in French as the mockups; another language
// swaps these modules (HUD rules, § 2). The words are split by
// domain under `texts/`, and the first-launch journey and the
// privacy page have their own modules there.

import { chrome } from "./texts/chrome";
import { conversation } from "./texts/conversation";
import { firstLaunch } from "./texts/first-launch";
import { history } from "./texts/history";
import { settings } from "./texts/settings";

export type { ActionOutcome, BadgeState, TurnEnd } from "./texts/vocabulary";

/** The locale dates and times are written in (`Intl`). */
export const LOCALE = "fr-FR";

export const texts = {
  ...chrome,
  ...conversation,
  ...history,
  ...firstLaunch,
  ...settings,
} as const;

export { journeyTexts, refusalTexts } from "./texts/bridge";
export { closedTexts, coreTexts, panelTexts } from "./texts/core";
