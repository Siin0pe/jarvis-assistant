// The permissions' rules and folders: how a rule on one value reads under
// its tool, the revision after an accepted update, and the folder the field
// may send.
import { describe, expect, it } from "vitest";
import type { PermissionSettings } from "../protocol/PermissionSettings";
import { accepted, folderProblem, patternText, refusalText, valueRules, withoutRule } from "./permissions";

const SETTINGS: PermissionSettings = {
  revision: 1,
  rules: [{ tool: "mail.send", argument: "/to", pattern: "paul@exemple.fr", effect: "allow" }],
  protectedFolders: [],
  forbiddenFolders: ["C:\\Banque"],
  folderDeletion: false,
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

  it("reads a tool's rules on one value, each with its place in the settings, and leaves its rules on every call", () => {
    const settings: PermissionSettings = {
      ...SETTINGS,
      rules: [
        { tool: "files.write", argument: "/path", pattern: "D:\\Projets", effect: "allow" },
        { tool: "mail.send", argument: null, pattern: null, effect: "ask" },
        ...SETTINGS.rules,
        { tool: "mail.send", argument: "/to", pattern: "spam@exemple.fr", effect: "deny" },
      ],
    };
    expect(valueRules(settings, "mail.send")).toEqual([
      { index: 2, value: "paul@exemple.fr", text: "Toujours autorisé pour paul@exemple.fr" },
      { index: 3, value: "spam@exemple.fr", text: "Toujours refusé pour spam@exemple.fr" },
    ]);
    expect(valueRules(settings, "files.write")[0].text).toBe("Toujours autorisé pour D:\\Projets");
    expect(valueRules(settings, "web.search")).toEqual([]);
  });

  it("shows a rule's escaped value as it was written", () => {
    const settings = { ...SETTINGS, rules: [{ tool: "files.delete", argument: "/path", pattern: "C:\\a[*].txt", effect: "allow" as const }] };
    expect(valueRules(settings, "files.delete")[0].value).toBe("C:\\a*.txt");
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
