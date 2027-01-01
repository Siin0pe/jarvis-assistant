import { describe, expect, it } from "vitest";

import { offlineConnections, offlineLines } from "./offline";
import type { ConnectionInfo } from "./protocol/ConnectionInfo";
import type { HomeEntry } from "./protocol/HomeEntry";

const server = (id: string, url: string): ConnectionInfo => ({
  connection: { kind: "online", id, name: id, url, publisher: null },
  state: { status: "connecting" },
  home: `${id}.line`,
});

const SERVERS = [server("far", "https://example.com/mcp"), server("near", "http://127.0.1.1:8123/mcp")];

describe("without internet", () => {
  it("keeps the connections to a server on this computer", () => {
    expect(offlineConnections(SERVERS).map((info) => info.connection.id)).toEqual(["near"]);
  });

  it("drops the line of a connection that reaches the internet", () => {
    const line = (source: string): HomeEntry => ({ source, lead: null, text: { en: source, fr: source }, untilMs: null, open: null });
    const kept = offlineLines([line("far.line"), line("near.line")], [], SERVERS);
    expect(kept.map((one) => one.source)).toEqual(["near.line"]);
  });
});
