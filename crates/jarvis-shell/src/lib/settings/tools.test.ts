// A tool's permission in « Fonctions »: read from the rules and the tool's
// default, and written as one rule on the whole tool (ADR-0084).
import { describe, expect, it } from "vitest";
import type { PermissionRule } from "../protocol/PermissionRule";
import type { PermissionSettings } from "../protocol/PermissionSettings";
import type { ToolPolicy } from "../protocol/ToolPolicy";
import { allAsked, defaultLevel, level, risk, toolTitle, withLevel } from "./tools";

const policy = (name: string, readOnly: boolean, confirm: ToolPolicy["confirm"] = null): ToolPolicy => ({
  name,
  confirm,
  confirmWhen: null,
  access: readOnly ? "reads" : "changes",
  summary: null,
  paths: [],
  ids: [],
  alwaysAllowBy: null,
  untrustedOutput: false,
  liveData: false,
  opens: [],
  showsScreen: false,
});

const settings = (rules: PermissionRule[] = []): PermissionSettings => ({
  revision: 1,
  rules,
  protectedFolders: [],
  forbiddenFolders: [],
});

const whole = (tool: string, effect: PermissionRule["effect"]): PermissionRule => ({
  tool,
  argument: null,
  pattern: null,
  effect,
});

const READ = policy("files.read", true);
const WRITE = policy("files.write", false);
const DELETE = policy("files.delete", false, "delete_file");
const SEND = policy("mail.send", false, "send_mail");
const SEARCH: ToolPolicy = { ...policy("files.search", false), access: "changesNothing" };

describe("risk", () => {
  it("reads a read, then a deletion, else a change", () => {
    expect(risk(READ)).toBe("read");
    expect(risk(DELETE)).toBe("delete");
    expect(risk(WRITE)).toBe("change");
    expect(risk(SEND)).toBe("change");
  });

  it("reads a reminder cancelled as a deletion, like a file deleted", () => {
    expect(risk(policy("reminders.cancel", false, "delete_data"))).toBe("delete");
  });

  it("reads a tool that changes nothing as a read, though the gate announces it", () => {
    expect(risk(SEARCH)).toBe("read");
  });
});

describe("toolTitle", () => {
  it("prefers the French label, then the summary, then the name", () => {
    expect(toolTitle({ ...READ, label: { en: "Read", fr: "Lire un fichier" } })).toBe("Lire un fichier");
    expect(toolTitle({ ...READ, summary: { en: "Read {/path}", fr: "Lire {/path}" } })).toBe("Lire {/path}");
    expect(toolTitle(READ)).toBe("files.read");
  });
});

describe("defaultLevel", () => {
  it("asks for a tool with a reason to confirm, else runs", () => {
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

  it("ignores a rule on a value", () => {
    const value: PermissionRule = { tool: "files.read", argument: "/path", pattern: "/a", effect: "deny" };
    expect(level(settings([value]), READ)).toBe("always");
  });

  it("takes each of the three choices on a tool that sends a mail", () => {
    for (const wanted of ["always", "ask", "never"] as const) {
      expect(level(withLevel(settings(), SEND, wanted), SEND)).toBe(wanted);
    }
    expect(level(settings([whole("mail.send", "allow")]), SEND)).toBe("always");
  });
});

describe("withLevel", () => {
  const value: PermissionRule = { tool: "files.delete", argument: "/path", pattern: "/a", effect: "allow" };

  it("replaces the tool's whole rules by one, and keeps the rules on a value", () => {
    const before = settings([value, whole("files.delete", "deny")]);
    expect(withLevel(before, DELETE, "never").rules).toEqual([value, whole("files.delete", "deny")]);
    expect(withLevel(before, READ, "ask").rules).toEqual([...before.rules, whole("files.read", "ask")]);
  });

  it("writes no rule for what the tool's default already does", () => {
    const before = settings([value, whole("files.delete", "deny")]);
    expect(withLevel(before, DELETE, "ask").rules).toEqual([value]);
    expect(withLevel(settings([whole("files.read", "ask")]), READ, "always").rules).toEqual([]);
  });

  it("writes « Toujours » on a tool that asks for confirmation", () => {
    expect(withLevel(settings(), SEND, "always").rules).toEqual([whole("mail.send", "allow")]);
  });

  it("asks every tool with one change", () => {
    const after = allAsked(settings(), [READ, WRITE, DELETE]);
    expect(after.rules).toEqual([whole("files.read", "ask"), whole("files.write", "ask")]);
    expect([READ, WRITE, DELETE].map((p) => level(after, p))).toEqual(["ask", "ask", "ask"]);
  });
});
