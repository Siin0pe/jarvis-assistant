// How large the full screen writes an answer (JAR-185).
import { describe, expect, it } from "vitest";
import { FULL_SIZE_CHARS, answerSize } from "./size";

const words = (text: string) => text.split(" ").map((w) => ({ text: w }));

describe("answerSize", () => {
  it("keeps the mockup's size for what its two lines hold", () => {
    expect(answerSize([])).toBe("full");
    expect(
      answerSize(
        words(
          "Deux tests d'intégration échouent, tous deux sur le délai de connexion à la base.",
        ),
      ),
    ).toBe("full");
    expect(answerSize(words("a".repeat(FULL_SIZE_CHARS - 1)))).toBe("full");
  });

  it("writes smaller past them", () => {
    expect(answerSize(words("a".repeat(FULL_SIZE_CHARS)))).toBe("compact");
    expect(
      answerSize(words(Array.from({ length: 40 }, () => "mot").join(" "))),
    ).toBe("compact");
  });
});
