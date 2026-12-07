// The e-mail template surface's data (JAR-163), as JAR-169 proposes the
// `mail_template` surface: text only, never HTML. The plugin (jarvis.mail,
// JAR-30) writes the template and names the fields left to complete; the
// HUD shows it and puts what the user types where each field goes. It gives
// way to the generated protocol type once JAR-169 is built.

/** A piece of a line: plain text, or the place of a field to complete. */
export type TemplatePart = { kind: "text"; text: string } | { kind: "field"; field: string };

/** One piece of information the template still needs. */
export interface TemplateField {
  id: string;
  /** The field's label on the right (« Numéro de commande »). */
  label: string;
  /** What stands in the text until it is filled (« n° à compléter »). */
  hole: string;
  /** The field's placeholder (« Par exemple 4821 »). */
  example: string;
}

/** A template, ready to be completed. */
export interface MailTemplate {
  id: string;
  /** Its name in the list (« Retard de livraison »). */
  name: string;
  to: string;
  subject: TemplatePart[];
  /** The body, one entry per paragraph; a line break inside one is `\n`. */
  body: TemplatePart[][];
  /** The fields, in the order the right column asks for them. */
  fields: TemplateField[];
}

/** What the user typed, by field id. */
export type FieldValues = Readonly<Record<string, string>>;

/** The value a field holds, or `null` while it is empty (blank counts as empty). */
export function filled(values: FieldValues, field: string): string | null {
  const value = values[field]?.trim() ?? "";
  return value === "" ? null : value;
}

/** The fields still empty, in the template's order. */
export function missingFields(template: MailTemplate, values: FieldValues): TemplateField[] {
  return template.fields.filter((field) => filled(values, field.id) === null);
}

/**
 * The text « Copier le texte » puts on the clipboard: the recipient, the
 * subject and the body, each field replaced by its value, or by its hole in
 * brackets while it is empty, so a message copied too soon says what lacks.
 */
export function plainText(template: MailTemplate, values: FieldValues, labels: { to: string; subject: string }): string {
  const holes = new Map(template.fields.map((field) => [field.id, field.hole]));
  const line = (parts: TemplatePart[]) =>
    parts
      .map((part) => (part.kind === "text" ? part.text : (filled(values, part.field) ?? `[${holes.get(part.field) ?? part.field}]`)))
      .join("");
  return [`${labels.to} : ${template.to}`, `${labels.subject} : ${line(template.subject)}`, "", template.body.map(line).join("\n\n")].join(
    "\n",
  );
}
