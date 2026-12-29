// The permissions' folders: the revision after an accepted update, the
// folder the field may send, and a refused change.
import { describe, expect, it } from "vitest";
import type { PermissionSettings } from "../protocol/PermissionSettings";
import { accepted, folderProblem, refusalText } from "./permissions";

const SETTINGS: PermissionSettings = {
  revision: 1,
  rules: [{ tool: "mail.send", effect: "allow" }],
  protectedFolders: [],
  forbiddenFolders: ["C:\\Banque"],
  folderDeletion: false,
};

describe("permissions", () => {
  it("takes the next revision once accepted, wrapping as a u32", () => {
    expect(accepted(SETTINGS)).toEqual({ ...SETTINGS, revision: 2 });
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
