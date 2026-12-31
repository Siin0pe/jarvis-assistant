import { describe, expect, it } from "vitest";
import type { ToolContent } from "../../protocol/ToolContent";
import type { TurnView } from "../../stores/hud";
import { listedSources, sourcesOf } from "./sources";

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
      { title: "Pool", site: "postgresql.org", url: "https://www.postgresql.org/docs", searched: false, shownAtMs: null },
      { title: "name", site: "jestjs.io", url: "http://jestjs.io/a", searched: false, shownAtMs: null },
    ]);
  });

  it("takes a blank title for no title", () => {
    expect(sourcesOf(turn([link("https://a.example", "  ")]))).toEqual([{ title: "name", site: "a.example", url: "https://a.example/", searched: false, shownAtMs: null }]);
  });

  it("lists an address once", () => {
    expect(sourcesOf(turn([link("https://a.example", "A")], [link("https://a.example/", "A again")]))).toEqual([
      { title: "A", site: "a.example", url: "https://a.example/", searched: false, shownAtMs: null },
    ]);
  });

  it("leaves out what is not a web page", () => {
    expect(sourcesOf(turn([link("file:///etc/hosts"), link("javascript:alert(1)"), link("not an address")]))).toEqual([]);
  });

  it("lists a page of this computer with no address to link", () => {
    expect(sourcesOf(turn([link("http://127.0.0.1:8080/x", "Local")]))).toEqual([
      { title: "Local", site: "127.0.0.1", url: null, searched: false, shownAtMs: null },
    ]);
  });

  it("lists the sections of a page as that page", () => {
    expect(sourcesOf(turn([link("https://a.example/d#one", "A"), link("https://a.example/d#two", "B")]))).toEqual([
      { title: "A", site: "a.example", url: "https://a.example/d#one", searched: false, shownAtMs: null },
    ]);
  });

  it("marks a page the web search read", () => {
    const read = turn([link("https://a.example", "A")]);
    Object.assign(read.steps[0]!, { call: { pluginId: "jarvis.websearch" } });
    expect(sourcesOf(read)[0]?.searched).toBe(true);
  });

  it.each(["failed", "refused"])("reads no page from a %s result", (outcome) => {
    const broken = turn([link("https://a.example/404")]);
    Object.assign(broken.steps[0].result!, { outcome });
    expect(sourcesOf(broken)).toEqual([]);
  });

  it("has nothing without a turn", () => {
    expect(sourcesOf(null)).toEqual([]);
  });
});

describe("listedSources", () => {
  const pages = (n: number) => Array.from({ length: n }, (_, i) => ({ title: `p${i}`, site: "a.example", url: null, searched: false, shownAtMs: null }));

  it("shows six pages and counts the others", () => {
    expect(listedSources(pages(6))).toEqual({ rows: pages(6), more: 0 });
    expect(listedSources(pages(9))).toEqual({ rows: pages(6), more: 3 });
  });
});
