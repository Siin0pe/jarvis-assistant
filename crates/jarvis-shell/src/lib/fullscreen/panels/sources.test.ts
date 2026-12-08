import { describe, expect, it } from "vitest";
import type { ToolContent } from "../../protocol/ToolContent";
import type { TurnView } from "../../stores/hud";
import { sourcesOf } from "./sources";

const link = (uri: string, title: string | null = null): ToolContent => ({
  type: "resource_link",
  uri,
  name: "name",
  title,
  description: null,
  mimeType: null,
});

const turn = (...results: (ToolContent[] | null)[]): TurnView =>
  ({
    steps: results.map((content, i) => ({
      id: `c${i}`,
      result: content === null ? null : { callId: `c${i}`, content, outcome: "done", undo: null },
    })),
  }) as unknown as TurnView;

describe("sourcesOf", () => {
  it("lists the web pages of every result, by title else name, with their site", () => {
    expect(
      sourcesOf(turn([{ type: "text", text: "x" }, link("https://www.postgresql.org/docs", "Pool")], null, [link("http://jestjs.io/a")])),
    ).toEqual([
      { title: "Pool", site: "postgresql.org" },
      { title: "name", site: "jestjs.io" },
    ]);
  });

  it("lists an address once", () => {
    expect(sourcesOf(turn([link("https://a.example", "A")], [link("https://a.example/", "A again")]))).toEqual([
      { title: "A", site: "a.example" },
    ]);
  });

  it("leaves out what is not a web page", () => {
    expect(sourcesOf(turn([link("file:///etc/hosts"), link("javascript:alert(1)"), link("not an address")]))).toEqual([]);
  });

  it("has nothing without a turn", () => {
    expect(sourcesOf(null)).toEqual([]);
  });
});
