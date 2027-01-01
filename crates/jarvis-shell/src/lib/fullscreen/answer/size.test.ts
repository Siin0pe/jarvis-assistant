// How large the full screen writes an answer.
import { describe, expect, it } from "vitest";
import { addDelta, emptyAnswer } from "../../stores/answer";
import { ANSWER_LINES, FULL_SIZE_CHARS, answerLines, answerSize, longLines } from "./size";

/** The words the store makes of `text`, as one delta. */
function words(text: string) {
  const answer = emptyAnswer();
  addDelta(answer, text, 0);
  return answer.words;
}

describe("answerSize", () => {
  it("keeps the mockup's size for what the box's lines hold", () => {
    expect(answerSize([])).toBe("full");
    expect(answerSize(words("Deux tests d'intégration échouent, tous deux sur le délai de connexion à la base."))).toBe(
      "full",
    );
    expect(answerSize(words("a".repeat(FULL_SIZE_CHARS)))).toBe("full");
    const line = FULL_SIZE_CHARS / ANSWER_LINES;
    expect(answerSize(words(`${"a".repeat(line - 1)} ${"b".repeat(FULL_SIZE_CHARS - line)}`))).toBe("full");
    // An answer of two and a half lines keeps the full size.
    expect(answerSize(words(Array.from({ length: 40 }, () => "mot").join(" ")))).toBe("full");
  });

  it("writes smaller past them", () => {
    expect(answerSize(words("a".repeat(FULL_SIZE_CHARS + 1)))).toBe("compact");
    expect(answerSize(words(Array.from({ length: 70 }, () => "mot").join(" ")))).toBe("compact");
  });

  it("writes smaller sooner in the two lines of a short window", () => {
    const answer = words("a".repeat(FULL_SIZE_CHARS / 2 + 1));
    expect([answerSize(answer), answerSize(answer, answerLines(600))]).toEqual(["full", "compact"]);
    expect(answerLines(900)).toBe(ANSWER_LINES);
  });

  it("counts a line break as the rest of its line", () => {
    // Short, but five lines: more than the box's four.
    expect(answerSize(words("1. Lait\n2. Pain\n3. Œufs\n4. Café\n5. Thé"))).toBe("compact");
    expect(answerSize(words("Oui.\nC'est fait."))).toBe("full");
    expect(answerSize(words("1. Lait\n2. Pain\n3. Œufs\n4. Café"))).toBe("full");
  });
});

describe("longLines", () => {
  it("fills what the request and the links leave under the core, two lines at least", () => {
    // 1440 x 900: 235 px under the core, a line of request.
    expect(longLines(235, 25.5, 1)).toBe(8);
    // 960 x 600: short of the sixth line by less than a px.
    expect(longLines(176, 22.5, 5 / 6)).toBe(6);
    expect(longLines(60, 25.5, 1)).toBe(2);
  });
});
