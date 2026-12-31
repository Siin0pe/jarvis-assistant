// The settings' « Confidentialité » page: where to erase, and the folders to
// open.

import { msg } from "../language.svelte";

/** The settings' « Confidentialité » page: where to erase, and the folders to open. */
export const privacyTexts = {
  get eraseTitle() { return msg("privacy-eraseTitle"); },
  get memories() { return msg("privacy-memories"); },
  get conversations() { return msg("privacy-conversations"); },
  get foldersTitle() { return msg("privacy-foldersTitle"); },
  get dataUsedTitle() { return msg("privacy-dataUsedTitle"); },
  get dataFolder() { return msg("privacy-dataFolder"); },
  get logs() { return msg("privacy-logs"); },
  get open() { return msg("privacy-open"); },
  get openFailed() { return msg("privacy-openFailed"); },
} as const;
