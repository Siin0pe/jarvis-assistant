import assert from "node:assert/strict";
import test from "node:test";

import { checkCatalogues, checkGuide, parseCatalogue, scanPattern } from "./check-i18n.mjs";

const LANGUAGES = ["fr", "en"];

function catalogues(en, fr, extra = {}) {
  return new Map([
    ["crates/a/texts/en.ftl", en],
    ["crates/a/texts/fr.ftl", fr],
    ...Object.entries(extra),
  ]);
}

test("catalogues with the same messages and variables pass", () => {
  const problems = checkCatalogues(
    catalogues(
      "greeting = Hello { $name }\npick = { $count ->\n    [one] One { $name }\n   *[other] { $count } messages\n}\nlabel = Label\n    .title = Title { $name }\n",
      "greeting = Bonjour { $name }\npick = { $count ->\n    [one] Un { $name }\n   *[other] { $count } messages\n}\nlabel = Libellé\n    .title = Titre { $name }\n",
    ),
    LANGUAGES,
  );
  assert.deepEqual(problems, []);
});

test("a message missing or left over in a language fails", () => {
  const missing = checkCatalogues(catalogues("hello = Hello\nbye = Bye", "hello = Bonjour"), LANGUAGES);
  assert.equal(missing.length, 1);
  assert.match(missing[0], /fr\.ftl: missing bye, present in .*en\.ftl/);

  const extra = checkCatalogues(catalogues("hello = Hello", "hello = Bonjour\nextra = Trop"), LANGUAGES);
  assert.equal(extra.length, 1);
  assert.match(extra[0], /fr\.ftl: extra is not in .*en\.ftl/);
});

test("a message whose variables differ between languages fails", () => {
  const problems = checkCatalogues(
    catalogues("hello = Hello { $name } { $count }", "hello = Bonjour { $name }"),
    LANGUAGES,
  );
  assert.equal(problems.length, 1);
  assert.match(problems[0], /fr\.ftl: hello takes \$name, .*en\.ftl takes \$count, \$name/);
});

test("a missing attribute is a missing message part", () => {
  const problems = checkCatalogues(
    catalogues("button = Go\n    .title = Go there", "button = Aller"),
    LANGUAGES,
  );
  assert.equal(problems.length, 1);
  assert.match(problems[0], /missing button\.title/);
});

test("variables in a quoted function argument are not message variables", () => {
  const en = "say = { FUNC(\"$ignored\", $name) }\n";
  const fr = "say = { FUNC(\"$ignored\", $name) }\n";
  assert.deepEqual(checkCatalogues(catalogues(en, fr), LANGUAGES), []);
  assert.deepEqual([...scanPattern(en.slice(en.indexOf("=") + 1)).variables], ["name"]);
  const extra = checkCatalogues(catalogues(en, "say = { FUNC(\"$ignored\", $name) } { $more }"), LANGUAGES);
  assert.equal(extra.length, 1);
  assert.match(extra[0], /\$more/);
});

test("a language of Lang without a catalogue, or a language outside Lang, fails", () => {
  const missing = checkCatalogues(new Map([["crates/a/texts/en.ftl", "hi = Hi"]]), LANGUAGES);
  assert.equal(missing.length, 1);
  assert.match(missing[0], /crates\/a\/texts\/fr\.ftl is missing/);

  const unknown = checkCatalogues(
    catalogues("hi = Hi", "hi = Salut", { "crates/a/texts/de.ftl": "hi = Hallo" }),
    LANGUAGES,
  );
  assert.ok(unknown.some((problem) => /de\.ftl: language de is not declared in Lang/.test(problem)));
});

test("a malformed catalogue, a repeated id and a file outside texts fail", () => {
  assert.ok(
    parseCatalogue("broken = { $name", "broken.ftl").problems.some((problem) => /unclosed placeable/.test(problem)),
  );
  assert.ok(
    parseCatalogue("same = One\nsame = Two", "same.ftl").problems.some((problem) => /repeated message id/.test(problem)),
  );
  assert.ok(
    parseCatalogue("    .title = Orphan", "orphan.ftl").problems.some((problem) => /indented line outside a message/.test(problem)),
  );
  const misplaced = checkCatalogues(
    new Map([
      ["crates/a/locales/en.ftl", "hi = Hi"],
      ["crates/a/locales/fr.ftl", "hi = Salut"],
    ]),
    LANGUAGES,
  );
  assert.ok(misplaced.some((problem) => /must sit in texts\/<lang>\.ftl/.test(problem)));
});

test("no catalogue found fails", () => {
  const problems = checkCatalogues(new Map(), LANGUAGES);
  assert.equal(problems.length, 1);
  assert.match(problems[0], /no Fluent catalogue found/);
});

test("an indented # is text, so its variables are compared", () => {
  const problems = checkCatalogues(
    catalogues("list = Items:\n    # { $count }", "list = Articles :\n    # aucun"),
    LANGUAGES,
  );
  assert.equal(problems.length, 1);
  assert.match(problems[0], /fr\.ftl: list takes/);
});

test("a file with a per-language entry that the guide leaves out fails", () => {
  const sources = new Map([
    ["crates/a/src/rules.rs", "mod en;\nmod fr;\n"],
    ["crates/a/src/word.rs", "match lang {\n    Lang::Fr => 1,\n}\n"],
    ["crates/a/src/listed.rs", "pub(crate) mod fr;\n"],
    ["crates/a/src/none.rs", "let lang = Lang::Fr;\n"],
    ["crates/a/src/rules/tests.rs", "mod fr;\n"],
  ]);
  const problems = checkGuide(sources, "- `crates/a/src/listed.rs`\n");
  assert.deepEqual(
    problems.map((problem) => problem.split(" ")[1]),
    ["crates/a/src/rules.rs", "crates/a/src/word.rs"],
  );
});
