// @vitest-environment happy-dom
// The web search popup (JAR-161): the answer's citations are buttons that
// put their source forward and move the focus to it; the sources are
// numbered links that open in the system's browser, a page not read is
// greyed, an address that is not a web page gets no link; nothing renders
// HTML.
import { flushSync } from "svelte";
import { describe, expect, it } from "vitest";
import { texts } from "../../texts";
import { find, render } from "../../ui/test/mount";
import { AT_REST } from "../motion";
import { citedSource, linkOf, type WebAnswer } from "./sources";
import WebSearchPopup from "./WebSearchPopup.svelte";

const data: WebAnswer = {
  question: "Quels serveurs MCP de recherche web gratuits peut-on brancher ?",
  query: "serveur MCP recherche web gratuit",
  answer: [
    [{ text: "L'API de Brave a une offre gratuite" }, { cite: 1 }, { text: ". SearXNG s'héberge" }, { cite: 2 }],
    [{ text: "Une source qui n'existe pas" }, { cite: 9 }],
  ],
  sources: [
    { title: "Brave Search API", domain: "brave.com", url: "https://brave.com/search/api/", opened: true },
    { title: "SearXNG", domain: "docs.searxng.org", url: "http://docs.searxng.org/", opened: true },
    { title: "<b>Comparatif</b>", domain: "example.org", url: "javascript:alert(1)", opened: false },
  ],
};

function popup(props: { emphasis?: number | null; elapsedMs?: number; reducedMotion?: boolean } = {}) {
  return render(WebSearchPopup, { data, motion: AT_REST, elapsedMs: 60_000, onclose: () => {}, ...props });
}

const cites = (root: HTMLElement) => [...root.querySelectorAll<HTMLButtonElement>("button.cite")];
const rows = (root: HTMLElement) => [...root.querySelectorAll<HTMLElement>(".source")];

describe("WebSearchPopup", () => {
  it("names itself by the number of sources, and shows the query under « Sources »", () => {
    const root = popup();
    expect(find(root, "h2").textContent).toBe("Jarvis a trouvé trois sources");
    const aside = find(root, "section.aside");
    expect(find(aside, "h3").textContent).toBe("Sources");
    expect(aside.textContent).toContain("Recherche : serveur MCP recherche web gratuit");
    expect(aside.textContent).toContain("Seule la recherche est sortie de cet ordinateur");
  });

  it("makes each citation a named button", () => {
    const [first, second, unknown] = cites(popup());
    expect(first.textContent).toBe("1");
    expect(first.getAttribute("aria-label")).toBe("Source 1 : Brave Search API");
    expect(second.getAttribute("aria-label")).toBe("Source 2 : SearXNG");
    // A number the list does not have cannot be followed.
    expect(unknown.disabled).toBe(true);
    expect(unknown.getAttribute("aria-label")).toBe("Source 9 introuvable");
  });

  it("puts a source forward while its citation is pointed at or focused, and the citation while its source is", () => {
    const root = popup();
    const [first, second] = cites(root);
    first.dispatchEvent(new PointerEvent("pointerenter"));
    flushSync();
    expect(rows(root).map((row) => row.classList.contains("on"))).toEqual([true, false, false]);
    expect(first.classList.contains("on")).toBe(true);
    first.dispatchEvent(new PointerEvent("pointerleave"));
    flushSync();
    expect(rows(root).some((row) => row.classList.contains("on"))).toBe(false);
    second.focus();
    flushSync();
    expect(rows(root)[1].classList.contains("on")).toBe(true);
    // From the list's side: the source's link puts its citation forward.
    second.blur();
    rows(root)[0].dispatchEvent(new PointerEvent("pointerenter"));
    flushSync();
    expect(first.classList.contains("on")).toBe(true);
    expect(second.classList.contains("on")).toBe(false);
  });

  it("keeps the focused source forward while the pointer crosses another citation", () => {
    const root = popup();
    const [first, second] = cites(root);
    second.focus();
    first.dispatchEvent(new PointerEvent("pointerenter"));
    first.dispatchEvent(new PointerEvent("pointerleave"));
    flushSync();
    expect(rows(root).map((row) => row.classList.contains("on"))).toEqual([false, true, false]);
  });

  it("puts forward a source without a link when a citation sends the focus to it", () => {
    const root = render(WebSearchPopup, {
      data: { ...data, answer: [[{ text: "x" }, { cite: 3 }]] },
      motion: AT_REST,
      elapsedMs: 60_000,
      onclose: () => {},
    });
    cites(root)[0].click();
    flushSync();
    expect(document.activeElement).toBe(rows(root)[2]);
    expect(rows(root)[2].classList.contains("on")).toBe(true);
  });

  it("moves the focus to the source when a citation is pressed", () => {
    const root = popup();
    cites(root)[1].click();
    flushSync();
    expect(document.activeElement).toBe(rows(root)[1]);
    expect(rows(root)[1].classList.contains("on")).toBe(true);
  });

  it("follows the owner's emphasis whatever the pointer does", () => {
    const root = popup({ emphasis: 2 });
    expect(rows(root).map((row) => row.classList.contains("on"))).toEqual([false, true, false]);
  });

  it("links a web page in a new context, never one that is not", () => {
    const [brave, searx, other] = rows(popup());
    expect(brave.tagName).toBe("A");
    expect(brave.getAttribute("href")).toBe("https://brave.com/search/api/");
    expect(brave.getAttribute("target")).toBe("_blank");
    expect(brave.getAttribute("rel")).toBe("noopener noreferrer");
    expect(searx.getAttribute("href")).toBe("http://docs.searxng.org/");
    expect(other.tagName).toBe("DIV");
    expect(other.hasAttribute("href")).toBe(false);
  });

  it("greys a page found but not read, and shows a plugin's text as text", () => {
    const root = popup();
    const other = rows(root)[2];
    expect(other.classList.contains("unopened")).toBe(true);
    expect(other.textContent).toContain("Trouvé, pas ouvert");
    expect(other.textContent).not.toContain("example.org");
    expect(rows(root)[0].classList.contains("unopened")).toBe(false);
    expect(root.querySelector("b")).toBeNull();
    expect(other.textContent).toContain("<b>Comparatif</b>");
  });

  it("brings the sources in one after another", () => {
    const opacity = (root: HTMLElement) => [...root.querySelectorAll("li")].map((li) => Number(li.style.opacity));
    // 0.6 s after the opening, the first row only starts.
    expect(opacity(popup({ elapsedMs: 600 }))).toEqual([0, 0, 0]);
    const midway = opacity(popup({ elapsedMs: 1100 }));
    expect(midway[0]).toBeGreaterThan(midway[1]);
    expect(midway[1]).toBeGreaterThan(0);
    expect(midway[2]).toBe(0);
    // A row not drawn yet can be neither clicked nor reached.
    expect([...popup({ elapsedMs: 1100 }).querySelectorAll("li")].map((li) => li.inert)).toEqual([false, false, true]);
    // In place: no style left on the rows.
    const settled = [...popup({ elapsedMs: 2500 }).querySelectorAll("li")];
    expect(settled.map((li) => li.getAttribute("style") ?? "")).toEqual(["", "", ""]);
  });

  it("brings every source in at once when the core asks for less motion (JAR-246)", () => {
    const rows = [...popup({ elapsedMs: 600, reducedMotion: true }).querySelectorAll("li")];
    expect(rows.map((li) => li.getAttribute("style") ?? "")).toEqual(["", "", ""]);
    expect(rows.map((li) => li.inert)).toEqual([false, false, false]);
  });
});

describe("linkOf", () => {
  it("never links this machine's own addresses", () => {
    for (const url of ["http://localhost:1420/", "https://tauri.localhost/x", "http://127.0.0.1:8080/", "http://[::1]/"]) {
      expect(linkOf(url)).toBeNull();
    }
  });

  it("keeps http and https addresses only", () => {
    expect(linkOf("https://brave.com/a?b=1")).toBe("https://brave.com/a?b=1");
    expect(linkOf("HTTP://Example.org")).toBe("http://example.org/");
    for (const url of ["javascript:alert(1)", "file:///etc/passwd", "data:text/html,x", "mailto:a@b.c", "brave.com", ""]) {
      expect(linkOf(url)).toBeNull();
    }
  });
});

describe("the heading", () => {
  it("counts the sources in words, and says when there is none", () => {
    expect(texts.popups.web.found(0)).toBe("Jarvis n'a trouvé aucune source");
    expect(texts.popups.web.found(1)).toBe("Jarvis a trouvé une source");
    expect(texts.popups.web.found(4)).toBe("Jarvis a trouvé quatre sources");
    expect(texts.popups.web.found(12)).toBe("Jarvis a trouvé 12 sources");
  });
});

describe("citedSource", () => {
  it("finds a source by its number from 1, and nothing out of range", () => {
    expect(citedSource(data.sources, 1)?.title).toBe("Brave Search API");
    for (const cite of [0, -1, 4, 1.5]) expect(citedSource(data.sources, cite)).toBeUndefined();
  });
});
