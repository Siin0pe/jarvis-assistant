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
    const written = "[0] et [4], puis argv[1], été[1], split()[1], grid[0][1].";
    expect(citedParts(written, 3)).toEqual([written]);
  });
});
