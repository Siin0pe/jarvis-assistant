// What « Fonctions » reads of a connection: its state line, its tools as
// the permission table sees them, the refusals, the address typed and what
// a server says of its sign-in.
import { describe, expect, it } from "vitest";
import type { CatalogueEntry } from "../protocol/CatalogueEntry";
import type { ConnectionInfo } from "../protocol/ConnectionInfo";
import type { ConnectionState } from "../protocol/ConnectionState";
import { texts } from "../texts";
import {
  addedAt,
  connectionLine,
  connectionRefusal,
  connectionTools,
  current,
  following,
  looksLikeAddress,
  MANY_TOOLS,
  matching,
  manyToolsWarning,
  proposal,
  proposedName,
  typedAddress,
  unlisted,
} from "./connections";
import { level } from "./tools";

const AGENDA: ConnectionInfo = {
  connection: { kind: "online", id: "c1", name: "Agenda", url: "https://agenda.example/mcp", publisher: null },
  state: { status: "disconnected" },
};

describe("connections", () => {
  it("says each state, a failure as a problem", () => {
    expect(connectionLine({ status: "authorizing" })).toEqual({ text: texts.connections.authorizing, problem: false });
    expect(connectionLine({ status: "connected", tools: [] }).text).toBe("Connectée");
    expect(connectionLine({ status: "failed", failure: "authorization_refused" })).toEqual({
      text: "Connexion refusée.",
      problem: true,
    });
    expect(connectionLine({ status: "failed", failure: "authorization_timed_out" }).text).toBe(
      "La connexion a expiré.",
    );
  });

  it("follows the published state, and leaves out a connection removed", () => {
    const other: ConnectionInfo = { ...AGENDA, connection: { ...AGENDA.connection, id: "c2" } };
    const shown = current([AGENDA, other], { c1: { status: "connecting" }, c2: null });
    expect(shown).toEqual([{ connection: AGENDA.connection, state: { status: "connecting" } }]);
    // The line's source stays: the full screen drops it offline.
    expect(current([{ ...AGENDA, home: "agenda.line" }], {})[0]?.home).toBe("agenda.line");
  });

  it("names the published connection ids the list does not hold", () => {
    const published = { c1: { status: "disconnected" as const }, c2: { status: "connecting" as const }, c3: null };
    expect(unlisted([AGENDA], published)).toEqual(["c2"]);
    expect(unlisted([AGENDA], { c1: null })).toEqual([]);
  });

  it("gives a connected server's tools the default the core published: « Demander » when it asks", () => {
    const tools = connectionTools({
      status: "connected",
      tools: [
        {
          name: "events.create",
          description: "Crée un événement.",
          effect: { changes: true, reversible: true, leaves: true, ask: "default" },
        },
      ],
    });
    expect(tools.map((tool) => [tool.name, tool.effect.changes, tool.untrustedOutput])).toEqual([
      ["events.create", true, true],
    ]);
    const settings = { revision: 1, rules: [], protectedFolders: [], forbiddenFolders: [], folderDeletion: false };
    expect(level(settings, tools[0])).toBe("ask");
    expect(connectionTools({ status: "disconnected" })).toEqual([]);
  });

  it("warns when more tools than the model chooses among well are given to it", () => {
    const tools = connectionTools({
      status: "connected",
      tools: Array.from({ length: MANY_TOOLS + 2 }, (_, n) => ({
        name: `tool_${n}`,
        description: "Un outil.",
        effect: { changes: true, reversible: true, leaves: true, ask: "default" as const },
      })),
    });
    const settings = { revision: 1, rules: [], protectedFolders: [], forbiddenFolders: [], folderDeletion: false };
    expect(manyToolsWarning(tools, settings)).toBe(
      "42 outils, c'est beaucoup pour Jarvis : mets « Jamais » sur ceux qui ne te servent pas.",
    );
    const never = (name: string) => ({ tool: name, effect: "deny" as const });
    const cut = { ...settings, rules: [never("tool_0"), never("tool_1")] };
    expect(manyToolsWarning(tools, cut)).toBeNull();
    expect(manyToolsWarning(tools, null)).toBeNull();
  });

  it("says why a command was refused", () => {
    expect(connectionRefusal({ code: "connection_exists", connectionId: "c1" })).toBe(texts.connections.dialog.exists);
    expect(connectionRefusal({ code: "connection_failed", failure: "unreachable" })).toBe(
      texts.connections.failures.unreachable,
    );
    expect(connectionRefusal({ code: "unknown_connection", connectionId: "c1" })).toBe(
      texts.connections.refused.unknown,
    );
  });

  it("takes an https address, or http on the loopback, with no credentials or fragment", () => {
    expect(typedAddress("  https://mcp.example.com/mcp ")).toBe("https://mcp.example.com/mcp");
    expect(typedAddress("http://127.0.0.1:8080/mcp")).toBe("http://127.0.0.1:8080/mcp");
    expect(typedAddress("http://mcp.example.com/mcp")).toBeNull();
    expect(typedAddress("https://user:pw@mcp.example.com/")).toBeNull();
    expect(typedAddress("https://mcp.example.com/#tools")).toBeNull();
    expect(typedAddress("mcp.example.com")).toBeNull();
    expect(proposedName("https://mcp.example.com/mcp")).toBe("mcp.example.com");
  });

  it("shows who signs the user in and the rights asked, before anything is added", () => {
    expect(
      proposal({
        url: "https://mcp.example.com/mcp",
        authorization: { issuer: "https://accounts.example.com", scopes: ["calendar", "mail"], registration: "dynamic" },
      }),
    ).toEqual({ signIn: "accounts.example.com", account: true, scopes: "calendar, mail", unsupported: false });
    expect(proposal({ url: "https://mcp.example.com/mcp", authorization: null })).toEqual({
      signIn: texts.connections.dialog.noSignIn,
      account: false,
      scopes: null,
      unsupported: false,
    });
    expect(
      proposal({
        url: "https://mcp.example.com/mcp",
        authorization: { issuer: null, scopes: [], registration: "unsupported" },
      }).unsupported,
    ).toBe(true);
  });

  it("filters the known servers by name, publisher or what they open", () => {
    const summaries: Record<string, string> = {
      google_calendar: "Tes événements et tes disponibilités",
      gmail: "Tes mails et tes brouillons",
      google_drive: "Tes fichiers et leurs contenus",
      google_sheets: "Tes tableaux et leurs cellules",
      google_docs: "Tes documents et leur texte",
      google_slides: "Tes présentations et leurs diapos",
    };
    const entry = (id: CatalogueEntry["id"], name: string): CatalogueEntry => ({
      id,
      name: { en: name, fr: name },
      connectionName: name,
      publisher: "Google",
      url: `https://${id}.example/mcp`,
      reads: [],
      changes: [],
      signIn: "client_of_jarvis",
      summary: { en: name, fr: summaries[id] ?? name },
      icon: "M3 6h18v13H3z",
      link: {
        title: { en: "Link it", fr: "Le lier" },
        gives: { en: "It gives access", fr: "Ça donne accès" },
        action: { en: "Link", fr: "Lier" },
      },
    });
    const entries = [
      entry("google_calendar", "Google Agenda"),
      entry("gmail", "Gmail"),
      entry("google_drive", "Google Drive"),
      entry("google_sheets", "Google Sheets"),
      entry("google_docs", "Google Docs"),
      entry("google_slides", "Google Slides"),
    ];
    const ids = (query: string) => matching(entries, query).map((one) => one.id);
    expect(ids("")).toEqual(["google_calendar", "gmail", "google_drive", "google_sheets", "google_docs", "google_slides"]);
    expect(ids(" GMAIL ")).toEqual(["gmail"]);
    expect(ids("google")).toEqual(["google_calendar", "gmail", "google_drive", "google_sheets", "google_docs", "google_slides"]);
    expect(ids("événements")).toEqual(["google_calendar"]);
    expect(ids("fichiers")).toEqual(["google_drive"]);
    expect(ids("tableaux")).toEqual(["google_sheets"]);
    expect(ids("documents")).toEqual(["google_docs"]);
    expect(ids("présentations")).toEqual(["google_slides"]);
    expect(ids("https://gmail.example/mcp")).toEqual([]);
  });

  it("tells an address from a service's name, and finds one already recorded", () => {
    expect(looksLikeAddress("https://mcp.example.com")).toBe(true);
    expect(looksLikeAddress("mcp.example.com/mcp")).toBe(true);
    expect(looksLikeAddress("localhost:3000")).toBe(true);
    expect(looksLikeAddress("localhost/mcp")).toBe(true);
    expect(looksLikeAddress("Carnet Plus")).toBe(false);
    expect(looksLikeAddress("Notion")).toBe(false);
    expect(addedAt([AGENDA], "https://agenda.example/mcp")).toBe(AGENDA);
    expect(addedAt([AGENDA], "https://agenda.example/other")).toBeNull();
  });

  it("waits until the state the connect was asked on has changed", () => {
    const failed: ConnectionState = { status: "failed", failure: "authorization_refused" };
    const waiting = { kind: "waiting", signingIn: false };
    expect(following(failed, failed, false)).toEqual(waiting);
    expect(following({ ...failed }, failed, false)).toEqual({ kind: "failed", failure: "authorization_refused" });
    expect(following({ status: "disconnected" }, null, false)).toEqual(waiting);
    expect(following({ status: "authorizing" }, null, false)).toEqual({ kind: "waiting", signingIn: true });
    expect(following({ status: "connected", tools: [] }, null, false)).toEqual({ kind: "connected" });
    expect(following({ ...failed }, null, true)).toEqual(waiting);
  });
});
