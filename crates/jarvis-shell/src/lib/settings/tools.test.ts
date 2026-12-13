// A tool's permission in « Fonctions »: read from the rules and the mode,
// and written as one rule on the whole tool (ADR-0084).
import { describe, expect, it } from "vitest";
import type { PermissionRule } from "../protocol/PermissionRule";
import type { PermissionSettings } from "../protocol/PermissionSettings";
import type { ToolPolicy } from "../protocol/ToolPolicy";
import { allAsked, level, modeAsks, offers, risk, toolTitle, withLevel } from "./tools";

const policy = (name: string, readOnly: boolean, confirm: ToolPolicy["confirm"] = null): ToolPolicy => ({
  name,
  confirm,
  confirmWhen: null,
  readOnly,
  shallow: false,
  summary: null,
  paths: [],
  alwaysAllowBy: null,
  untrustedOutput: false,
});

const settings = (validation: PermissionSettings["validation"], rules: PermissionRule[] = []): PermissionSettings => ({
  revision: 1,
  validation,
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

describe("risk", () => {
  it("reads readOnly, then a deletion, else a change", () => {
    expect(risk(READ)).toBe("read");
    expect(risk(DELETE)).toBe("delete");
    expect(risk(WRITE)).toBe("change");
    expect(risk(SEND)).toBe("change");
  });
});

describe("toolTitle", () => {
  it("prefers the French label, then the summary, then the name", () => {
    expect(toolTitle({ ...READ, label: { en: "Read", fr: "Lire un fichier" } })).toBe("Lire un fichier");
    expect(toolTitle({ ...READ, summary: { en: "Read {/path}", fr: "Lire {/path}" } })).toBe("Lire {/path}");
    expect(toolTitle(READ)).toBe("files.read");
  });
});

describe("modeAsks", () => {
  it("follows the gate's validation modes", () => {
    expect([READ, WRITE, DELETE].map((p) => modeAsks(p, "off"))).toEqual([false, false, false]);
    expect([READ, WRITE, DELETE].map((p) => modeAsks(p, "sensitive"))).toEqual([false, false, true]);
    expect([READ, WRITE, DELETE].map((p) => modeAsks(p, "actions"))).toEqual([false, true, true]);
    expect([READ, WRITE, DELETE].map((p) => modeAsks(p, "all"))).toEqual([true, true, true]);
  });
});

describe("level", () => {
  it("is what the mode does without a rule of its own", () => {
    expect(level(settings("sensitive"), READ)).toBe("always");
    expect(level(settings("sensitive"), DELETE)).toBe("ask");
    expect(level(settings("actions"), WRITE)).toBe("ask");
  });

  it("reads a rule on the whole tool, deny over ask over allow", () => {
    expect(level(settings("all", [whole("files.read", "allow")]), READ)).toBe("always");
    expect(level(settings("off", [whole("files.read", "ask")]), READ)).toBe("ask");
    expect(level(settings("off", [whole("files.read", "ask"), whole("files.read", "deny")]), READ)).toBe("never");
    expect(level(settings("off", [whole("files.read", "allow"), whole("files.read", "ask")]), READ)).toBe("ask");
  });

  it("ignores a rule on a value, and an allow on a tool that asks for confirmation", () => {
    const value: PermissionRule = { tool: "files.read", argument: "/path", pattern: "/a", effect: "deny" };
    expect(level(settings("sensitive", [value]), READ)).toBe("always");
    expect(level(settings("sensitive", [whole("files.delete", "allow")]), DELETE)).toBe("ask");
  });
});

describe("offers", () => {
  it("never offers « Toujours » on a tool the mode asks for confirmation", () => {
    expect(offers(settings("sensitive"), DELETE, "always")).toBe(false);
    expect(offers(settings("sensitive"), DELETE, "ask")).toBe(true);
    expect(offers(settings("off"), DELETE, "always")).toBe(true);
    expect(offers(settings("all"), READ, "always")).toBe(true);
  });
});

describe("withLevel", () => {
  const value: PermissionRule = { tool: "files.delete", argument: "/path", pattern: "/a", effect: "allow" };

  it("replaces the tool's whole rules by one, and keeps the rules on a value", () => {
    const before = settings("sensitive", [value, whole("files.delete", "deny")]);
    expect(withLevel(before, DELETE, "never").rules).toEqual([value, whole("files.delete", "deny")]);
    expect(withLevel(before, READ, "ask").rules).toEqual([...before.rules, whole("files.read", "ask")]);
  });

  it("writes no rule for what the mode already does", () => {
    const before = settings("sensitive", [value, whole("files.delete", "deny")]);
    expect(withLevel(before, DELETE, "ask").rules).toEqual([value]);
    expect(withLevel(settings("sensitive", [whole("files.read", "ask")]), READ, "always").rules).toEqual([]);
  });

  it("asks every tool with one change", () => {
    const after = allAsked(settings("sensitive"), [READ, WRITE, DELETE]);
    expect(after.rules).toEqual([whole("files.read", "ask"), whole("files.write", "ask")]);
    expect([READ, WRITE, DELETE].map((p) => level(after, p))).toEqual(["ask", "ask", "ask"]);
  });
});
