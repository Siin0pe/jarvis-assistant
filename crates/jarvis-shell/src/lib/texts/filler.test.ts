// The human's rule for the HUD's words (JAR-333): a sentence is kept only
// if it says what to do or tells something new. No reassurance (« rien ne
// quitte ton ordinateur »), no exclamation mark. Every string the HUD shows
// is read here, the templates called with sample values, so a filler
// sentence written later fails this test.

import { describe, expect, it } from "vitest";
import { coreTexts, journeyTexts, panelTexts, refusalTexts, texts } from "../texts";

/** Every string reachable from `value`, each template called with samples. */
function strings(value: unknown, path: string, out: [string, string][]): [string, string][] {
  if (typeof value === "string") {
    out.push([path, value]);
  } else if (typeof value === "function") {
    // A template takes words, counts or lists: try each kind of sample.
    for (const sample of ["X", 2, ["X"]]) {
      let result: unknown;
      try {
        result = value(...Array.from({ length: value.length }, () => sample));
      } catch {
        continue;
      }
      strings(result, `${path}(${JSON.stringify(sample)})`, out);
    }
  } else if (Array.isArray(value)) {
    value.forEach((item, index) => strings(item, `${path}[${index}]`, out));
  } else if (value !== null && typeof value === "object") {
    for (const [key, item] of Object.entries(value)) strings(item, `${path}.${key}`, out);
  }
  return out;
}

const all = strings({ texts, coreTexts, panelTexts, journeyTexts, refusalTexts }, "", []);

/** Reassurance the human refused, and its variants. */
const REASSURANCE = [
  /rien n'est sorti/i,
  /ne quitte/i,
  /tout reste/i,
  /reste sur cet ordinateur/i,
  /restent ici/i,
  /tout tourne/i,
  /tournent ici/i,
  /sans connexion/i,
  /rien n'est choisi/i,
  /à ta place/i,
  /pour en profiter/i,
  /sont ignorées/i,
  /je suis là/i,
];

describe("the HUD's words", () => {
  it("reads every text, the templates included", () => {
    expect(all.length).toBeGreaterThan(400);
  });

  it("never reassures the user", () => {
    for (const [path, text] of all) {
      for (const pattern of REASSURANCE) expect(text, path).not.toMatch(pattern);
    }
  });

  it("never exclaims", () => {
    for (const [path, text] of all) expect(text, path).not.toContain("!");
  });

  it("says nothing when nothing left the computer", () => {
    expect(texts.popups.privacy.nothing_sent).toBeNull();
    expect(texts.popups.privacy.analyzed_locally_not_saved).toBeNull();
  });
});
