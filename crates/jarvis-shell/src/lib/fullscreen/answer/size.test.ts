// How large the full screen writes an answer (JAR-185).
import { describe, expect, it } from "vitest";
import { FULL_SIZE_CHARS, answerSize } from "./size";

const words = (text: string) =>
  text.split("\n").flatMap((line, l) => line.split(" ").map((w, i) => ({ text: w, line: l > 0 && i === 0 })));

describe("answerSize", () => {
  it("keeps the mockup's size for what its two lines hold", () => {
    expect(answerSize([])).toBe("full");
    expect(answerSize(words("Deux tests d'intégration échouent, tous deux sur le délai de connexion à la base."))).toBe(
      "full",
    );
    expect(answerSize(words("a".repeat(FULL_SIZE_CHARS)))).toBe("full");
    expect(answerSize(words(`${"a".repeat(FULL_SIZE_CHARS / 2 - 1)} ${"b".repeat(FULL_SIZE_CHARS / 2)}`))).toBe("full");
  });

  it("writes smaller past them", () => {
    expect(answerSize(words("a".repeat(FULL_SIZE_CHARS + 1)))).toBe("compact");
    expect(answerSize(words(Array.from({ length: 40 }, () => "mot").join(" ")))).toBe("compact");
  });

  it("counts a line break as the rest of its line", () => {
    // Short, but four lines: more than the mockup's two.
    expect(answerSize(words("1. Lait\n2. Pain\n3. Œufs\n4. Café"))).toBe("compact");
    expect(answerSize(words("Oui.\nC'est fait."))).toBe("full");
  });
});
