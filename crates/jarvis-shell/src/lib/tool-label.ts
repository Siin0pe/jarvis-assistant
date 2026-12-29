// A tool's name for the user: the label its declaration gives,
// in the language of the settings, English by default. The words come from
// the core; the HUD only picks the language.

import { localizedIn, type LocalizedText } from "./localized";
import type { Lang } from "./protocol/Lang";
import type { ToolLabel } from "./protocol/ToolLabel";

/** `label` in `language`, with the language found; `null` for a tool that declares none. */
export function toolLabel(label: ToolLabel | null | undefined, language: Lang | null | undefined): LocalizedText | null {
  return label == null ? null : localizedIn(label, language);
}
