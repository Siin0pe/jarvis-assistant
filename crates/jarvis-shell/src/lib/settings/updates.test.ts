// The pure rules of « Mises à jour » (JAR-159): sizes, the download's
// words, the release notes as text, and the refusals.

import { describe, expect, it } from "vitest";
import type { UpdateState } from "../protocol/UpdateState";
import { checkedAtText, commandRefusal, downloadProgress, noteBlocks, settingsRefusal, sizeText } from "./updates";

function downloading(doneBytes: number, totalBytes: number | null): Extract<UpdateState, { phase: "downloading" }> {
  return { phase: "downloading", version: "0.2.0", doneBytes, totalBytes };
}

describe("sizeText", () => {
  it("writes a package's size as the mockup does", () => {
    expect(sizeText(84_000_000)).toBe("84 Mo");
    expect(sizeText(1_500_000_000)).toBe("1,5 Go");
    expect(sizeText(20_000)).toBe("20 ko");
    expect(sizeText(999)).toBe("999 o");
  });
});

describe("downloadProgress", () => {
  it("gives the share and the words when the size is known", () => {
    expect(downloadProgress(downloading(42_000_000, 84_000_000))).toEqual({
      value: 0.5,
      valueText: "42 Mo sur 84 Mo",
    });
  });

  it("has no share when the size is unknown, and still says the bytes", () => {
    expect(downloadProgress(downloading(20_000_000, null))).toEqual({
      value: undefined,
      valueText: "20 Mo téléchargés",
    });
  });

  it("reads a size of zero as unknown, never as a division", () => {
    expect(downloadProgress(downloading(1, 0)).value).toBeUndefined();
  });
});

describe("noteBlocks", () => {
  it("groups consecutive bullets, keeps headings and paragraphs, and drops the marks", () => {
    expect(
      noteBlocks(
        "# Nouveautés\n- **Plus rapide**\n- `L'orbe` se cache\n\nLe modèle ne change pas.\nVoir [la suite](https://example.com).",
      ),
    ).toEqual([
      { kind: "heading", text: "Nouveautés" },
      { kind: "list", items: ["Plus rapide", "L'orbe se cache"] },
      { kind: "text", text: "Le modèle ne change pas." },
      { kind: "text", text: "Voir la suite." },
    ]);
  });

  it("leaves HTML as text, never as markup", () => {
    expect(noteBlocks("<b>gras</b> et <script>alert(1)</script>")).toEqual([
      { kind: "text", text: "<b>gras</b> et <script>alert(1)</script>" },
    ]);
  });

  it("has nothing to show for empty notes", () => {
    expect(noteBlocks("")).toEqual([]);
  });
});

describe("checkedAtText", () => {
  it("writes the last check as the language writes a date", () => {
    const at = new Date(2026, 11, 1, 9, 42).getTime();
    expect(checkedAtText(at)).toBe("1 décembre 2026 à 09:42");
  });
});

describe("the refusals", () => {
  it("says a missing update service", () => {
    expect(commandRefusal({ code: "unavailable", command: "update.check" })).toBe(
      "Le service de mise à jour de cette version ne répond pas.",
    );
  });

  it("says what to do about another refusal", () => {
    expect(settingsRefusal({ code: "conflict", current: 2 })).toContain("changé entre-temps");
    expect(settingsRefusal({ code: "invalid_argument", reason: "non" })).toBe("Jarvis refuse ce réglage.");
    expect(settingsRefusal({ code: "model_unavailable" })).toBe("Jarvis n'a pas pu le faire. Réessaie dans un instant.");
  });
});
