// Every text the HUD shows, in French for now, as the mockups; English comes
// later by swapping these modules (HUD rules, § 2). The words are split by
// domain under `texts/` (JAR-284), and the first-launch journey and the
// privacy page have their own modules there (JAR-264).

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
export { coreTexts, panelTexts } from "./texts/core";
