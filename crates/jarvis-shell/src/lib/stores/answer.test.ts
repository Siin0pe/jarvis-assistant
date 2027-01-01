import { describe, expect, it } from "vitest";
import { loadFixture } from "../demo/fixtures";
import { addDelta, emptyAnswer, shownText, shownWord, type Answer } from "./answer";
import { apply, initialState } from "./hud";

function words(answer: Answer): string[] {
  return answer.words.map((w) => w.text);
}

describe("an answer is put together from its deltas", () => {
  it("joins a word cut across two deltas, and keeps the time of its first piece", () => {
    const answer = emptyAnswer();
    addDelta(answer, "Deux tests d'inté", 100);
    addDelta(answer, "gration échouent", 200);
    expect(words(answer)).toEqual(["Deux", "tests", "d'intégration", "échouent"]);
    expect(answer.words.map((w) => w.atMs)).toEqual([100, 100, 100, 200]);
  });

  it("starts a new word after a space that ends a delta or starts the next", () => {
    const answer = emptyAnswer();
    addDelta(answer, "Il est ", 100);
    addDelta(answer, "15", 200);
    addDelta(answer, " h", 300);
    expect(words(answer)).toEqual(["Il", "est", "15", "h"]);
  });

  it("marks a word that follows a line break, not one after a space", () => {
    const answer = emptyAnswer();
    addDelta(answer, "\nVoici :\n\n- **un**", 0);
    addDelta(answer, " essai", 10);
    expect(answer.words.map((w) => [w.text, w.line])).toEqual([
      ["Voici", false],
      [":", false],
      ["-", true],
      ["**un**", false],
      ["essai", false],
    ]);
  });

  it("marks a word that follows a blank line, split over deltas too", () => {
    const answer = emptyAnswer();
    addDelta(answer, "Un\n\ndeux\ntrois\n", 0);
    addDelta(answer, "\nquatre", 10);
    expect(answer.words.map((w) => [w.text, w.gap ?? false])).toEqual([
      ["Un", false],
      ["deux", true],
      ["trois", false],
      ["quatre", true],
    ]);
  });

  it("ignores a delta of spaces only, except for ending the word", () => {
    const answer = emptyAnswer();
    addDelta(answer, "a", 0);
    addDelta(answer, "  ", 1);
    addDelta(answer, "b", 2);
    expect(words(answer)).toEqual(["a", "b"]);
  });

  it("gives back every word of a streamed fixture, as the core wrote it", async () => {
    const events = await loadFixture("long_answer");
    if (events === null) throw new Error("no fixture long_answer");
    const state = initialState();
    for (const e of events) apply(state, e);
    const turn = state.turn;
    if (turn === null) throw new Error("no turn");
    expect(words(turn.answer)).toEqual(turn.text.split(/\s+/).filter((w) => w !== ""));
    // Each word took the time of a delta, in order.
    const times = turn.answer.words.map((w) => w.atMs);
    expect(times).toEqual([...times].sort((a, b) => a - b));
    expect(new Set(times).size).toBeGreaterThan(10);
  });
});

describe("a word is shown without the model's Markdown marks (JAR-317)", () => {
  it("hides emphasis and inline code marks at its edges, before punctuation too", () => {
    for (const [written, shown] of [
      ["**Risotto**", "Risotto"],
      ["**Risotto**:", "Risotto:"],
      ["*vraiment*,", "vraiment,"],
      ["***très***", "très"],
      ["`settings.get`", "settings.get"],
      ["**un", "un"],
      ["essai**.", "essai."],
    ]) {
      expect(shownWord(written)).toBe(shown);
    }
  });

  it("shows nothing for a heading's mark or a rule", () => {
    for (const written of ["#", "##", "######", "---", "***", "___"]) {
      expect(shownWord(written)).toBe("");
    }
  });

  it("keeps a list's mark, a word with an inner mark, and plain words", () => {
    for (const word of ["-", "1.", "2*3", "C#", "#1", "l'heure", "15", "a_b"]) {
      expect(shownWord(word)).toBe(word);
    }
  });

  it("keeps the characters of a comparison, a number, a path, a product and code", () => {
    for (const word of [">", ">5", ">=", "007.", "08)", "__init__.py", "C:\\Users\\a\\.ssh", "[a]:b", "2*3*4", "x**2+y**2", "f(x)*y*z", "handlers[name](event)", "&amp;"]) {
      expect(shownWord(word)).toBe(word);
    }
  });

  it("hides the marks of links and strikethrough, and keeps HTML as text", () => {
    expect(shownText("[doc](https://example.invalid)")).toBe("doc");
    expect(shownWord("~~faux~~")).toBe("faux");
    expect(shownWord("<b>x</b>")).toBe("<b>x</b>");
    expect(shownWord("<script>alert(1)</script>")).toBe("<script>alert(1)</script>");
  });

  it("stays readable while a mark that the next word closes is still open", () => {
    expect(shownText("Un **mot en gras** et `du code`.")).toBe("Un mot en gras et du code.");
    expect(shownText("**un")).toBe("un");
    expect(shownText("essai**.")).toBe("essai.");
    expect(shownText("de l'**eau** (**froide**)")).toBe("de l'eau (froide)");
    expect(shownText("les **API**s du **1**er")).toBe("les APIs du 1er");
  });
});

describe("a whole answer is shown without its marks, its layout kept", () => {
  it("hides each word's marks and keeps the spaces and line breaks", () => {
    expect(shownText("Voici :\n\n1. **Risotto** : *simple*.\n## Fin")).toBe("Voici :\n\n1. Risotto : simple.\n Fin");
  });
});

