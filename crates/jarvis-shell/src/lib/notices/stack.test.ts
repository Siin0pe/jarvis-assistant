import { describe, expect, it } from "vitest";
import type { Notice } from "../protocol/Notice";
import { stackOf } from "./stack";

function notice(id: string): Notice {
  return { id, pluginId: null, level: "info", text: id, spoken: false, actions: [] };
}

const ids = (list: Notice[]) => list.map((n) => n.id);

describe("the notices' stack", () => {
  it("is empty without notices", () => {
    expect(stackOf([])).toEqual({ hidden: 0, folded: null, open: [] });
  });

  it("shows a lone notice whole", () => {
    expect(stackOf([notice("a")])).toEqual({ hidden: 0, folded: null, open: [notice("a")] });
  });

  it("folds the oldest of those shown", () => {
    const stack = stackOf([notice("a"), notice("b"), notice("c")]);
    expect(stack.folded?.id).toBe("a");
    expect(ids(stack.open)).toEqual(["b", "c"]);
    expect(stack.hidden).toBe(0);
  });

  it("counts the oldest past three, and folds the oldest it shows", () => {
    const stack = stackOf(["a", "b", "c", "d", "e"].map(notice));
    expect(stack.hidden).toBe(2);
    expect(stack.folded?.id).toBe("c");
    expect(ids(stack.open)).toEqual(["d", "e"]);
  });
});
