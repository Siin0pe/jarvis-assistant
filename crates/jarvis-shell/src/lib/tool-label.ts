// A tool's name for the user (JAR-238): the label its declaration gives,
// in the language of the settings, English by default. The words come from
// the core; the HUD only picks the language.

import type { Lang } from "./protocol/Lang";
import type { ToolLabel } from "./protocol/ToolLabel";

/** `label` in `language`; `null` for a tool that declares none. */
export function toolLabel(label: ToolLabel | null | undefined, language: Lang | null | undefined): string | null {
  if (label == null) return null;
  return language === "fr" ? label.fr : label.en;
}
