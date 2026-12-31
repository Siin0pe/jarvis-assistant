import { describe, expect, it } from "vitest";
import { citedParts } from "./citations";

describe("citedParts", () => {
  it("cuts the text at each number that names a source", () => {
    expect(citedParts("Deux tests échouent [1], sur la base [2][3].", 3)).toEqual([
      "Deux tests échouent ",
      1,
      ", sur la base ",
      2,
      3,
      ".",
    ]);
  });

  it("keeps a number with no source, and an index in code, as written", () => {
    expect(citedParts("[0] et [4], puis argv[1].", 3)).toEqual(["[0] et [4], puis argv[1]."]);
  });
});
