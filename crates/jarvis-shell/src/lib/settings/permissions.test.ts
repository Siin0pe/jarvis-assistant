// The rules of « Autorisations »: how a rule reads, the revision
// after an accepted update, and the folder the field may send.
import { describe, expect, it } from "vitest";
import type { PermissionSettings } from "../protocol/PermissionSettings";
import { accepted, folderProblem, patternText, refusalText, ruleLine, withoutRule } from "./permissions";

const SETTINGS: PermissionSettings = {
  revision: 1,
  validation: "sensitive",
  rules: [{ tool: "mail.send", argument: "/to", pattern: "paul@exemple.fr", effect: "allow" }],
  protectedFolders: [],
  forbiddenFolders: ["C:\\Banque"],
};

describe("permissions", () => {
  it("shows an escaped value as it was written", () => {
    expect(patternText("C:\\Docs\\a[*]b[?][[][]][{][}].txt")).toBe("C:\\Docs\\a*b?[]{}.txt");
    // Linux and macOS, where `\` is part of a name.
    expect(patternText("/home/me/a[\\]b[\\][*]")).toBe("/home/me/a\\b\\*");
    // A wildcard written by hand stays as written, escaped parts included:
    // it must not read like one exact file.
    expect(patternText("/home/*.txt")).toBe("/home/*.txt");
    expect(patternText("/home/a[*]/*.txt")).toBe("/home/a[*]/*.txt");
  });

  it("reads a rule on one value, and one on a whole tool, each tool by its name", () => {
    const names = new Map([
      ["mail.send", "Envoyer un e-mail"],
      ["web.search", "Chercher sur le web"],
    ]);
    expect(ruleLine(SETTINGS.rules[0], names)).toEqual({
      title: "paul@exemple.fr",
      detail: "Envoyer un e-mail",
      effect: "Toujours autorisé",
    });
    expect(ruleLine({ tool: "web.search", argument: null, pattern: null, effect: "deny" }, names)).toEqual({
      title: "Chercher sur le web",
      detail: "Tous les appels de cet outil",
      effect: "Toujours refusé",
    });
  });

  it("keeps the core's name for a tool no plugin names", () => {
    expect(ruleLine(SETTINGS.rules[0]).detail).toBe("mail.send");
  });

  it("takes the next revision once accepted, wrapping as a u32", () => {
    expect(accepted(withoutRule(SETTINGS, 0))).toEqual({ ...SETTINGS, revision: 2, rules: [] });
    expect(accepted({ ...SETTINGS, revision: 4294967295 }).revision).toBe(0);
  });

  it("refuses only a folder already listed as typed", () => {
    expect(folderProblem(SETTINGS, " C:\\Banque ")).toContain("déjà");
    expect(folderProblem(SETTINGS, "C:\\Santé")).toBeNull();
    expect(folderProblem(SETTINGS, "  ")).toBeNull();
  });

  it("names a conflict and a refused change", () => {
    expect(refusalText({ code: "conflict", current: 3 })).toContain("entre-temps");
    expect(refusalText({ code: "invalid_argument", reason: "bad" })).toBe("Jarvis refuse ce changement.");
  });
});
