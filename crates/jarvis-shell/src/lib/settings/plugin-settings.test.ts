// A plugin's own settings: the fields from `plugin.settings`, the values for
// `plugin.configure`.
import { describe, expect, it } from "vitest";
import type { SettingDecl } from "../protocol/SettingDecl";
import { draftOf, settingsRefusal, valuesOf } from "./plugin-settings";

const decl = (key: string, kind: SettingDecl["kind"], required = false, value: SettingDecl["default"] = null): SettingDecl => ({
  key,
  label: { en: `English ${key}`, fr: key.toUpperCase() },
  kind,
  options: kind === "choice" ? ["a", "b"] : [],
  default: value,
  required,
});

/** `valuesOf`'s answer, its problem said in `language`. */
function answer(result: ReturnType<typeof valuesOf>, language: "en" | "fr" = "fr") {
  return "problem" in result ? { problem: result.problem(language) } : result;
}

const DECLS = [decl("region", "choice", false, "a"), decl("token", "secret", true), decl("count", "number"), decl("safe", "bool")];

describe("draftOf", () => {
  it("fills each field from the values, else the default, and never a secret", () => {
    expect(draftOf(DECLS, { count: 5, safe: true })).toEqual({ region: "a", token: "", count: "5", safe: true });
  });
});

describe("valuesOf", () => {
  it("sends every value, an empty optional field as null", () => {
    expect(answer(valuesOf(DECLS, { region: "b", token: "k", count: "", safe: false }, []))).toEqual({
      values: { region: "b", token: "k", count: null, safe: false },
    });
  });

  it("leaves a kept secret as it is when its field is empty", () => {
    expect(answer(valuesOf(DECLS, { region: "a", token: "", count: "2,5", safe: true }, ["token"]))).toEqual({
      values: { region: "a", count: 2.5, safe: true },
    });
  });

  it("says which field is missing or not a number", () => {
    expect(answer(valuesOf(DECLS, { region: "a", token: "", count: "", safe: true }, []))).toEqual({
      problem: "TOKEN : obligatoire.",
    });
    expect(answer(valuesOf(DECLS, { region: "a", token: "k", count: "dix", safe: true }, []))).toEqual({
      problem: "COUNT : écris un nombre.",
    });
  });

  it("names a field in the settings' language", () => {
    expect(answer(valuesOf(DECLS, { region: "a", token: "", count: "", safe: true }, []), "en")).toEqual({
      problem: "English token : obligatoire.",
    });
  });
});

describe("settingsRefusal", () => {
  it("says a core that cannot set them, and values it refuses", () => {
    expect(settingsRefusal({ code: "unavailable", command: "plugin.settings" })).toBe(
      "Cette fonction ne peut pas être réglée pour l'instant.",
    );
    expect(settingsRefusal({ code: "invalid_argument", reason: "x" })).toBe("Jarvis refuse ces valeurs.");
  });
});
