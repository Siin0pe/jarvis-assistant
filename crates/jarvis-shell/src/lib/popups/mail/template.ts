// The e-mail template surface's data (JAR-163), as the `mail_template`
// surface the core sends (JAR-169, ADR-0067): text only, never HTML. The
// plugin (jarvis.mail, JAR-30) writes the template and names the fields left
// to complete; the HUD shows it and puts what the user types where each field
// goes. The protocol's type is mapped by `surface.ts`; the HUD adds the `id`
// its list keys on, which is the template's name.

import type { MailField } from "../../protocol/MailField";
import type { MailTemplatePart } from "../../protocol/MailTemplatePart";
import type { MailTemplatePopup } from "../../protocol/MailTemplatePopup";

/** A template, ready to be completed. */
export type MailTemplate = Pick<MailTemplatePopup, "name" | "to" | "subject" | "body" | "fields"> & {
  /** The template's name, used as its key in the list. */
  id: string;
};

/** What the user typed, by field id. */
export type FieldValues = Readonly<Record<string, string>>;

/** The value a field holds, or `null` while it is empty (blank counts as empty). */
export function filled(values: FieldValues, field: string): string | null {
  const value = values[field]?.trim() ?? "";
  return value === "" ? null : value;
}

/** The fields still empty, in the template's order. */
export function missingFields(template: MailTemplate, values: FieldValues): MailField[] {
  return template.fields.filter((field) => filled(values, field.id) === null);
}

/**
 * The text « Copier le texte » puts on the clipboard: the recipient, the
 * subject and the body, each field replaced by its value, or by its hole in
 * brackets while it is empty, so a message copied too soon says what lacks.
 */
export function plainText(template: MailTemplate, values: FieldValues, labels: { to: string; subject: string }): string {
  const holes = new Map(template.fields.map((field) => [field.id, field.hole]));
  const line = (parts: MailTemplatePart[]) =>
    parts
      .map((part) => (part.kind === "text" ? part.text : (filled(values, part.field) ?? `[${holes.get(part.field) ?? part.field}]`)))
      .join("");
  return [`${labels.to} : ${template.to}`, `${labels.subject} : ${line(template.subject)}`, "", template.body.map(line).join("\n\n")].join(
    "\n",
  );
}
