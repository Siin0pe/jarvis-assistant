// Every text of the HUD speaks to the user in the second person singular:
// each string and template of `texts/` is read from its source, so a text
// added anywhere is checked with the others.
import ts from "typescript";
import { describe, expect, it } from "vitest";

const sources = import.meta.glob<string>("./texts/*.ts", { query: "?raw", import: "default", eager: true });

/** The string and template literals of a module, templates as written. */
function literals(file: string, source: string): string[] {
  const found: string[] = [];
  const visit = (node: ts.Node): void => {
    if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) {
      found.push(node.text);
    } else if (ts.isTemplateExpression(node)) {
      found.push([node.head.text, ...node.templateSpans.map((span) => span.literal.text)].join("…"));
    }
    ts.forEachChild(node, visit);
  };
  visit(ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true));
  return found;
}

/** « vous » and its possessives, and a verb in the second person plural. */
const PLURAL_YOU = /\b(vous|votre|vos|vôtres?)\b|\b(?!(?:chez|assez|nez)\b)\p{L}+ez\b/iu;

describe("the HUD's texts", () => {
  it("are read from every module of `texts/`", () => {
    expect(Object.keys(sources).length).toBeGreaterThan(0);
    for (const [file, source] of Object.entries(sources)) {
      expect(literals(file, source).length, file).toBeGreaterThan(0);
    }
  });

  it("speak to the user in the second person singular", () => {
    for (const [file, source] of Object.entries(sources)) {
      for (const text of literals(file, source)) expect(text, file).not.toMatch(PLURAL_YOU);
    }
  });

  it("refuse the plural « vous » and its verbs, and keep « chez »", () => {
    expect("Choisissez un modèle").toMatch(PLURAL_YOU);
    expect("Votre micro").toMatch(PLURAL_YOU);
    expect("Le modèle reste chez toi, assez vite").not.toMatch(PLURAL_YOU);
    expect("Choisis un modèle pour ta machine").not.toMatch(PLURAL_YOU);
  });
});
