import { describe, expect, it } from "vitest";
import { secondCard } from "./place";

describe("the render's card", () => {
  it("sits under the changes' card when the slide fits there", () => {
    expect(secondCard(434, 900)).toEqual({ top: 434, right: 48 });
  });

  it("sits beside it on a window too short, as at 960×600", () => {
    expect(secondCard(434, 600)).toEqual({ top: 48, right: 512 });
  });
});
