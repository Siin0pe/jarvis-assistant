// The card's rules read from the core's request: what it asks, what Enter
// does, what the voice hint says, and where its animation stands.
import { describe, expect, it } from "vitest";
import { loadFixture } from "../demo/fixtures";
import type { PermissionRequest } from "../protocol/PermissionRequest";
import {
  askedCalls,
  connectionCard,
  enterRuns,
  keyAnswer,
  linkedAccount,
  progress,
  question,
  quoted,
  voiceHint,
} from "./card";

async function cardOf(fixture: string): Promise<PermissionRequest> {
  const events = (await loadFixture(fixture)) ?? [];
  for (const { event } of events) if (event.type === "permission.request") return event.request;
  throw new Error(`no card in ${fixture}`);
}

/** A card of one call asked only because its tool is set to « Demander »: not risky. */
async function modeOnly(): Promise<PermissionRequest> {
  const card = structuredClone(await cardOf("permission_ask"));
  card.plan.calls[0].reason = null;
  card.always = "tool";
  return card;
}

describe("the card's rules", () => {
  it("asks the calls to validate, each by its tool's summary", async () => {
    const card = await cardOf("permission_command");
    expect(askedCalls(card).map(question)).toEqual(["Lancer npm test dans projets\\api ?"]);
  });

  it("lets Enter run only a step that is not risky; Escape always says no", async () => {
    for (const risky of ["permission_command", "permission_untrusted", "permission_ask"]) {
      const card = await cardOf(risky);
      expect(enterRuns(card), risky).toBe(false);
      expect(keyAnswer("Enter", card), risky).toBeNull();
      expect(keyAnswer("Escape", card), risky).toBe("deny");
    }
    const safe = await modeOnly();
    expect(keyAnswer("Enter", safe)).toBe("allow_once");
    expect(keyAnswer("a", safe)).toBeNull();
    const earlier = structuredClone(safe);
    earlier.plan.calls[0].reason = "earlier_id";
    expect(enterRuns(earlier)).toBe(false);
    expect(keyAnswer("Enter", earlier)).toBeNull();
  });

  it("names the spoken answers the core takes, only while the voice listens", async () => {
    const command = await cardOf("permission_command");
    expect(voiceHint(command, true)).toBe("both");
    expect(voiceHint(command, false)).toBeNull();
    // A mail after text from outside: the « oui » is given on screen.
    expect(voiceHint(await cardOf("permission_untrusted"), true)).toBe("no");
    // A step after text from outside that the core takes a spoken « oui » for.
    const local = { ...(await cardOf("permission_untrusted")), spokenYes: true };
    expect(voiceHint(local, true)).toBe("both");
  });

  it("knows the account a card offers to link, and nothing else", async () => {
    const card = structuredClone(await cardOf("permission_command"));
    expect(linkedAccount(card)).toBeNull();
    const call = card.plan.calls[0].call;
    call.pluginId = "jarvis.core";
    call.tool = "connections.link";
    for (const account of ["gmail", "google_calendar", "google_drive", "google_sheets", "google_docs", "google_slides", "outlook"]) {
      call.arguments = { account };
      expect(linkedAccount(card)).toBe(account);
    }
    call.arguments = { account: "outlook_calendar" };
    expect(linkedAccount(card)).toBeNull();
    // Another plugin's tool of the same name is not the core's.
    call.arguments = { account: "gmail" };
    call.pluginId = "jarvis.other";
    expect(linkedAccount(card)).toBeNull();
  });

  it("names the server a search found on its own card, and Enter never adds it", async () => {
    const card = structuredClone(await cardOf("permission_command"));
    expect(connectionCard(card)).toBeNull();
    const connection = {
      service: "Notion",
      server: { url: "https://mcp.notion.com/mcp", publisher: "notion.com", origin: "registry" as const, official: true },
    };
    card.plan.calls[0].connection = connection;
    card.plan.calls[0].reason = "sensitive_setting";
    card.always = "never";
    expect(connectionCard(card)).toEqual(connection);
    expect(enterRuns(card)).toBe(false);
    expect(keyAnswer("Enter", card)).toBeNull();
  });

  it("names each source of text from outside by its label, in quotes", () => {
    expect(quoted(["Lire un mail"])).toBe("« Lire un mail »");
    expect(quoted(["Lire un mail", "Lire le texte sélectionné"])).toBe("« Lire un mail », « Lire le texte sélectionné »");
  });

  it("eases from 0 to 1 over its duration, and holds outside it", () => {
    expect(progress(900, 1_000, 700)).toBe(0);
    expect(progress(1_000, 1_000, 700)).toBe(0);
    expect(progress(1_350, 1_000, 700)).toBeCloseTo(0.875);
    expect(progress(1_700, 1_000, 700)).toBe(1);
    expect(progress(5_000, 1_000, 700)).toBe(1);
  });
});
