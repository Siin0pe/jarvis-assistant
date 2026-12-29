// Every text of the HUD is a message of its catalogues (ADR-0175): nothing a
// user reads is written in the code, every message the code names exists and
// takes the arguments it is given, and the French speaks to the user in the
// second person singular.
import { parse } from "svelte/compiler";
import ts from "typescript";
import { describe, expect, it } from "vitest";
import { hudCatalogues, LANGUAGES } from "./i18n";
import { keyLabels } from "./keys";
import { texts } from "./texts";

// Vite reads the options of `import.meta.glob` from the source: each call writes them as a literal.
const french = import.meta.glob<string>("./texts/*/texts/fr.ftl", { query: "?raw", import: "default", eager: true });
const english = import.meta.glob<string>("./texts/*/texts/en.ftl", { query: "?raw", import: "default", eager: true });
const catalogue = import.meta.glob<string>("../../../jarvis-models/src/catalogue.rs", { query: "?raw", import: "default", eager: true });
const modules = import.meta.glob<string>("./texts/*.ts", { query: "?raw", import: "default", eager: true });
/** The HUD's other sources: the demo and the specimen pages are data, not texts. */
const sources = import.meta.glob<string>(
  [
    "../**/*.{ts,svelte}",
    "!../**/*.test.ts",
    "!../**/test/**",
    "!./demo/**",
    "!./design/specimen/**",
    "!./protocol/**",
    "!./texts/**",
  ],
  { query: "?raw", import: "default", eager: true },
);

function sourceFile(file: string, source: string): ts.SourceFile {
  return ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true);
}

/** The string literals of the code under `node`, imports and types left out. */
function literals(node: ts.Node): (ts.StringLiteralLike | ts.TemplateExpression)[] {
  const found: (ts.StringLiteralLike | ts.TemplateExpression)[] = [];
  const visit = (child: ts.Node): void => {
    if (ts.isImportDeclaration(child) || ts.isExportDeclaration(child) || ts.isTypeNode(child)) return;
    // A console message is the log's, in English.
    if (ts.isCallExpression(child) && child.expression.getText().startsWith("console.")) return;
    if (ts.isStringLiteralLike(child) || ts.isTemplateExpression(child)) found.push(child);
    ts.forEachChild(child, visit);
  };
  visit(node);
  return found;
}

/** The written text of a literal, a template's holes drawn as « … ». */
function written(node: ts.StringLiteralLike | ts.TemplateExpression): string {
  return ts.isStringLiteralLike(node)
    ? node.text
    : [node.head.text, ...node.templateSpans.map((span) => span.literal.text)].join("…");
}

/** An accented letter, or words opened by a capital: what a user would read. */
const PROSE = /[éèêëàâîïôùûçÉÈÀÊÎÔÇ]|^\p{Lu}\p{Ll}+[ '’]\p{L}+/u;
/** Written text that is not prose: a font's family. */
const NOT_PROSE = new Set(["Saira Condensed"]);
/** The attributes a user reads or hears. */
const READ = new Set([
  ...["alt", "aria-description", "aria-label", "aria-valuetext", "label", "placeholder", "title"],
  ...["description", "heading", "help", "hint", "note", "status", "subtitle"],
]);
/** One word opened by a capital: in the markup's braces, a text. */
const ONE_WORD = /^\p{Lu}\p{Ll}+…?$/u;
const WORD = /\p{L}{2}/u;

/** The texts written in a component's markup, in and outside its braces. */
function markupTexts(source: string): string[] {
  const found: string[] = [];
  const visit = (node: unknown): void => {
    if (Array.isArray(node)) return node.forEach(visit);
    if (typeof node !== "object" || node === null) return;
    const part = node as { type?: string; name?: string; data?: string; value?: unknown; quasis?: unknown[] };
    if (part.type === "StyleSheet" || part.type === "StyleDirective") return;
    if (part.type === "Text" && WORD.test(part.data ?? "")) found.push((part.data ?? "").trim());
    // A string of an expression, or a template's parts around its holes.
    const string =
      part.type === "Literal" && typeof part.value === "string"
        ? part.value
        : part.type === "TemplateElement"
          ? (part.value as { cooked?: string }).cooked
          : undefined;
    if (string !== undefined && (PROSE.test(string) || ONE_WORD.test(string)) && !NOT_PROSE.has(string)) {
      found.push(string);
    }
    if (part.type === "Attribute") {
      // Another attribute's text is a class or a state, not a text.
      if (READ.has(part.name ?? "")) visit(part.value);
      return;
    }
    Object.values(node).forEach(visit);
  };
  visit(parse(source, { modern: true }).fragment);
  return found;
}

/** What a component or module writes that belongs in a catalogue. */
function hardCoded(file: string, source: string): string[] {
  const svelte = file.endsWith(".svelte");
  const code = svelte ? [...source.matchAll(/<script[^>]*>([\s\S]*?)<\/script>/g)].map((m) => m[1]).join("\n") : source;
  const inCode = literals(sourceFile(file, code))
    .map(written)
    .filter((text) => PROSE.test(text) && !NOT_PROSE.has(text));
  return svelte ? [...markupTexts(source), ...inCode] : inCode;
}

/** The `msg(…)` calls of a module of `texts/`: the ids they may name and the arguments they pass. */
function messageCalls(file: string, source: string): { id: string; args: string[] | null }[] {
  const found: { id: string; args: string[] | null }[] = [];
  const visit = (node: ts.Node): void => {
    if (ts.isCallExpression(node) && node.expression.getText() === "msg") {
      const [id, args] = node.arguments;
      const passed =
        args !== undefined && ts.isObjectLiteralExpression(args)
          ? args.properties.map((property) => property.name?.getText() ?? "").sort()
          : null;
      // A conditional id names either of its two messages; a template is expanded below.
      for (const literal of literals(id)) {
        if (ts.isStringLiteralLike(literal) && literal.text.includes("-")) found.push({ id: literal.text, args: passed });
      }
    }
    ts.forEachChild(node, visit);
  };
  visit(sourceFile(file, source));
  return found;
}

/** The variables of each message of one language's files. */
function variables(files: Record<string, string>): Map<string, string[]> {
  const found = new Map<string, string[]>();
  for (const source of Object.values(files)) {
    for (const entry of source.split(/^(?=[A-Za-z])/m)) {
      const id = /^([A-Za-z][\w-]*) =/.exec(entry)?.[1];
      if (id === undefined) continue;
      found.set(id, [...new Set([...entry.matchAll(/\$([A-Za-z]\w*)/g)].map((m) => m[1]))].sort());
    }
  }
  return found;
}

describe("the HUD's texts", () => {
  it("are all messages: no module or component writes one", () => {
    expect(Object.keys(sources).length).toBeGreaterThan(100);
    for (const [file, source] of Object.entries(sources)) expect(hardCoded(file, source), file).toEqual([]);
  });

  it("are all messages in the modules of `texts/` too: every literal there names one", () => {
    expect(Object.keys(modules).length).toBeGreaterThan(0);
    for (const [file, source] of Object.entries(modules)) {
      const stray = literals(sourceFile(file, source)).filter((literal) => {
        for (let node: ts.Node = literal; node.parent !== undefined; node = node.parent) {
          const parent = node.parent;
          if (ts.isCallExpression(parent) && parent.expression.getText() === "msg") return false;
          // A quoted property name, and the kind of list `names` joins.
          if (ts.isPropertyAssignment(parent) && parent.name === node) return false;
          if (ts.isNewExpression(parent) && parent.expression.getText() === "Intl.ListFormat") return false;
        }
        return written(literal) !== "";
      });
      expect(stray.map(written), file).toEqual([]);
    }
  });

  it("refuse a text written in the markup, an attribute or the code", () => {
    expect(hardCoded("a.svelte", "<p>Bonjour</p>")).toEqual(["Bonjour"]);
    expect(hardCoded("a.svelte", '<button aria-label="Close">×</button>')).toEqual(["Close"]);
    expect(hardCoded("a.ts", 'const a = "Fermé";')).toEqual(["Fermé"]);
    expect(hardCoded("a.svelte", '<p>{busy ? "Saving" : "Cancel"}</p>')).toEqual(["Saving", "Cancel"]);
    expect(hardCoded("a.svelte", '<SettingRow help="Try again" />')).toEqual(["Try again"]);
    expect(hardCoded("a.svelte", '<SwitchRow note="Try again" status={busy ? "Saving" : null} />')).toEqual([
      "Try again",
      "Saving",
    ]);
    expect(hardCoded("a.svelte", '<p class="one two" style:width="{w}px">{texts.title} ×</p>')).toEqual([]);
  });

  it("name only messages that exist, with the arguments they take", () => {
    const known = variables(english);
    const calls = Object.entries(modules).flatMap(([file, source]) => messageCalls(file, source));
    expect(calls.length).toBeGreaterThan(500);
    for (const { id, args } of calls) {
      expect(known.has(id), id).toBe(true);
      expect(args ?? [], id).toEqual(known.get(id));
    }
  });

  it("have a message in every language for each name built at run time", () => {
    for (const language of LANGUAGES) {
      expect(hudCatalogues.has("en", `chrome-languages-${language}`), language).toBe(true);
      expect(texts.languages.name(language)).not.toBe("");
      expect(hudCatalogues.has("en", `first-launch-onboarding-parts-voice-${language}`), language).toBe(true);
      expect(texts.onboarding.parts.voiceOf(language)).not.toBe("");
    }
    const keys = "Control+Shift+Alt+Option+Space+Enter+Escape+Backspace+Tab+Delete+Insert+Home+End+PageUp+PageDown+Numpad1";
    expect(keyLabels(keys, "windows")).toHaveLength(keys.split("+").length);
  });

  it("name no model of the catalogue, whose names come from the core", () => {
    const names = Object.values(catalogue).join("").matchAll(/model_name: "([A-Za-z-]*[A-Za-z])/g);
    const words = new Set([...names].flatMap((name) => name[1].split("-")));
    expect(words.size).toBeGreaterThan(0);
    for (const [file, source] of Object.entries({ ...french, ...english })) {
      // A version may follow the word, as in « Qwen4 »; a letter may not.
      for (const word of words) expect(source, file).not.toMatch(new RegExp(`(?<!\\p{L})${word}(?!\\p{L})`, "iu"));
    }
  });

  it("write no tool's id", () => {
    for (const [file, source] of Object.entries({ ...french, ...english })) {
      for (const line of source.split("\n")) {
        const value = line.replace(/^#.*|^[A-Za-z][\w-]* =/, "");
        expect(value, file).not.toMatch(/\p{L}_\p{L}/u);
      }
    }
  });

  it("speak to the user in the second person singular, in French", () => {
    expect(Object.keys(french).length).toBeGreaterThan(0);
    for (const [file, source] of Object.entries(french)) {
      for (const line of source.split("\n")) {
        if (!line.startsWith("#")) expect(line, file).not.toMatch(PLURAL_YOU);
      }
    }
  });

  it("refuse the plural « vous » and its verbs, and keep « chez »", () => {
    expect("Choisissez un modèle").toMatch(PLURAL_YOU);
    expect("Votre micro").toMatch(PLURAL_YOU);
    expect("Le modèle reste chez toi, assez vite").not.toMatch(PLURAL_YOU);
    expect("Choisis un modèle pour ta machine").not.toMatch(PLURAL_YOU);
  });
});

/** « vous » and its possessives, and a verb in the second person plural. */
const PLURAL_YOU = /\b(vous|votre|vos|vôtres?)\b|\b(?!(?:chez|assez|nez)\b)\p{L}+ez\b/iu;
