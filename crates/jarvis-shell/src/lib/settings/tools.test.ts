// @vitest-environment happy-dom
// A tool's permission in « Fonctions »: read from the rules and the tool's
// default, and written as one rule on the whole tool (ADR-0239).
import { setLanguage } from "../language.svelte";
import { describe, expect, it } from "vitest";
import type { PermissionRule } from "../protocol/PermissionRule";
import type { PermissionSettings } from "../protocol/PermissionSettings";
import type { ToolPolicy } from "../protocol/ToolPolicy";
import { allAsked, defaultLevel, level, offeredLevels, risk, toolTitle, withLevel } from "./tools";

const policy = (
  name: string,
  readOnly: boolean,
  ask: "never" | "default" | "each-time" = "never",
  reversible = true,
  leaves = false,
): ToolPolicy => ({
  name,
  effect: { changes: !readOnly, reversible, leaves, ask },
  confirmWhen: null,
  shallow: false,
  summary: null,
  paths: [],
  ids: [],
  alwaysAllowBy: null,
  untrustedOutput: false,
  opens: [],
});

const settings = (rules: PermissionRule[] = []): PermissionSettings => ({
  revision: 1,
  rules,
  protectedFolders: [],
  forbiddenFolders: [],
  folderDeletion: false,
});

const whole = (tool: string, effect: PermissionRule["effect"]): PermissionRule => ({
  tool,
  effect,
});

const READ = policy("files.read", true);
const WRITE = policy("files.write", false);
const DELETE = policy("files.delete", false, "default", false, false);
const SEND = policy("mail.send", false, "each-time", false, true);
const SEARCH = policy("files.search", true);

describe("risk", () => {
  it("reads a read, then a deletion, else a change", () => {
    expect(risk(READ)).toBe("read");
    expect(risk(DELETE)).toBe("delete");
    expect(risk(WRITE)).toBe("change");
    expect(risk(SEND)).toBe("change");
  });

  it("reads a reminder cancelled as a deletion, like a file deleted", () => {
    expect(risk(policy("reminders.cancel", false, "default", false, false))).toBe("delete");
  });

  it("reads a tool that changes nothing as a read", () => {
    expect(risk(SEARCH)).toBe("read");
  });
});

describe("toolTitle", () => {
  it("reads the label in the HUD's language, then the summary, then the name", () => {
    expect(toolTitle({ ...READ, label: { en: "Read", fr: "Lire un fichier" } })).toBe("Lire un fichier");
    expect(toolTitle({ ...READ, summary: { en: "Read {/path}", fr: "Lire {/path}" } })).toBe("Lire {/path}");
    expect(toolTitle(READ)).toBe("files.read");
    setLanguage("en");
    expect(toolTitle({ ...READ, label: { en: "Read", fr: "Lire un fichier" } })).toBe("Read");
    setLanguage("fr");
  });
});

describe("defaultLevel", () => {
  it("asks for a tool whose effect asks, else runs", () => {
    expect([READ, WRITE, DELETE, SEND].map(defaultLevel)).toEqual(["always", "always", "ask", "ask"]);
  });
});

describe("level", () => {
  it("is the tool's default without a rule of its own", () => {
    expect([READ, WRITE, DELETE, SEND].map((p) => level(settings(), p))).toEqual(["always", "always", "ask", "ask"]);
  });

  it("reads a rule on the whole tool, deny over ask over allow", () => {
    expect(level(settings([whole("files.read", "allow")]), READ)).toBe("always");
    expect(level(settings([whole("files.read", "ask")]), READ)).toBe("ask");
    expect(level(settings([whole("files.read", "ask"), whole("files.read", "deny")]), READ)).toBe("never");
    expect(level(settings([whole("files.read", "allow"), whole("files.read", "ask")]), READ)).toBe("ask");
  });

  it("shows an each-time tool as « Demander » even under an allow rule, and keeps « Jamais »", () => {
    expect(level(settings([whole("mail.send", "allow")]), SEND)).toBe("ask");
    expect(level(withLevel(settings(), SEND, "always"), SEND)).toBe("ask");
    expect(level(withLevel(settings(), SEND, "never"), SEND)).toBe("never");
  });
});

describe("offeredLevels", () => {
  it("offers no « Toujours » to a tool asked each time", () => {
    expect(offeredLevels(policy("mail.send", false, "each-time"))).toEqual(["ask", "never"]);
    expect(offeredLevels(policy("files.delete", false, "default"))).toEqual(["always", "ask", "never"]);
  });
});

describe("withLevel", () => {
  const other = whole("mail.send", "allow");

  it("replaces the tool's rules by one, and keeps the other tools' rules", () => {
    const before = settings([other, whole("files.delete", "allow"), whole("files.delete", "deny")]);
    expect(withLevel(before, DELETE, "never").rules).toEqual([other, whole("files.delete", "deny")]);
    expect(withLevel(before, READ, "ask").rules).toEqual([...before.rules, whole("files.read", "ask")]);
  });

  it("writes no rule for what the tool's default already does", () => {
    const before = settings([other, whole("files.delete", "deny")]);
    expect(withLevel(before, DELETE, "ask").rules).toEqual([other]);
    expect(withLevel(settings([whole("files.read", "ask")]), READ, "always").rules).toEqual([]);
  });

  it("writes « Toujours » on a tool that asks by default", () => {
    expect(withLevel(settings(), SEND, "always").rules).toEqual([whole("mail.send", "allow")]);
  });

  it("asks every tool with one change", () => {
    const after = allAsked(settings(), [READ, WRITE, DELETE]);
    expect(after.rules).toEqual([whole("files.read", "ask"), whole("files.write", "ask")]);
    expect([READ, WRITE, DELETE].map((p) => level(after, p))).toEqual(["ask", "ask", "ask"]);
  });
});
