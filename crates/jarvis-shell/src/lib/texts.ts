// Every text the HUD shows, read from the Fluent catalogues in the language
// of the settings (ADR-0248, HUD rules, § 2): each member is a getter, so
// read it where it is shown. The words are split by domain under `texts/`.

import { chrome } from "./texts/chrome";
import { conversation } from "./texts/conversation";
import { firstLaunch } from "./texts/first-launch";
import { history } from "./texts/history";
import { settings } from "./texts/settings";

export { locale } from "./language.svelte";
export type { ActionOutcome, BadgeState, TurnEnd } from "./texts/vocabulary";

/** A sentence kept in state: called where it is shown, so it follows the language. */
export type Sentence = () => string;

export const texts = {
  ...chrome,
  ...conversation,
  ...history,
  ...firstLaunch,
  ...settings,
} as const;

export { closedTexts, coreTexts, deafTexts, panelTexts } from "./texts/core";
