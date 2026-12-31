import { describe, expect, it } from "vitest";
import type { Notice } from "../protocol/Notice";
import { stackOf } from "./stack";

function notice(id: string): Notice {
  return { id, pluginId: null, level: "info", text: id, spoken: false, actions: [] };
}

const ids = (list: Notice[]) => list.map((n) => n.id);

describe("the notices' stack", () => {
  it("is empty without notices", () => {
    expect(stackOf([])).toEqual({ hidden: 0, shown: [] });
  });

  it("shows the newest first", () => {
    const stack = stackOf([notice("a"), notice("b"), notice("c")]);
    expect(ids(stack.shown)).toEqual(["c", "b", "a"]);
    expect(stack.hidden).toBe(0);
  });

  it("counts the oldest past three", () => {
    const stack = stackOf(["a", "b", "c", "d", "e"].map(notice));
    expect(stack.hidden).toBe(2);
    expect(ids(stack.shown)).toEqual(["e", "d", "c"]);
  });
});
