// The note a plugin picks for each popup (ADR-0067), and the settings'
// « Confidentialité » page.

import { msg } from "../language.svelte";
import type { PrivacyNote } from "../protocol/PrivacyNote";

/**
 * What left the computer, one line per closed `PrivacyNote` of the protocol
 * (ADR-0067), or `null` when nothing did: the popup then shows no
 * line. A plugin picks the note; the
 * HUD owns the words, so no plugin can say « nothing left » itself.
 */
export const PRIVACY: Record<PrivacyNote, string | null> = {
  analyzed_locally_not_saved: null,
  only_query_sent: null,
  nothing_sent: null,
  kept_undoable: null,
};

/** The settings' « Confidentialité » page: where to erase, and the folders to open. */
export const privacyTexts = {
  get eraseTitle() { return msg("privacy-eraseTitle"); },
  get memories() { return msg("privacy-memories"); },
  get conversations() { return msg("privacy-conversations"); },
  get foldersTitle() { return msg("privacy-foldersTitle"); },
  get dataFolder() { return msg("privacy-dataFolder"); },
  get logs() { return msg("privacy-logs"); },
  get open() { return msg("privacy-open"); },
  get openFailed() { return msg("privacy-openFailed"); },
} as const;
