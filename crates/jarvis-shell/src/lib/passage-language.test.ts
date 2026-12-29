// @vitest-environment happy-dom
// The passages the HUD shows from the core, the model or a manifest declare
// their language (WCAG 3.1.2): the settings' for tool labels and suggestions,
// the turn's for what was asked, answered and done.
import { describe, expect, it, vi } from "vitest";
import ApprovalCard from "./approval/ApprovalCard.svelte";
import type { Send } from "./bridge/send";
import Answer from "./fullscreen/answer/Answer.svelte";
import { coreCenter } from "./fullscreen/core/mode";
import RecentExchanges from "./fullscreen/exchanges/RecentExchanges.svelte";
import { activityRows } from "./fullscreen/panels/activity";
import ActivityPanel from "./fullscreen/panels/ActivityPanel.svelte";
import Suggestions from "./fullscreen/Suggestions.svelte";
import { actionsOf } from "./history/turns";
import { localizedIn } from "./localized";
import type { Event } from "./protocol/Event";
import type { PermissionRequest } from "./protocol/PermissionRequest";
import type { Turn } from "./protocol/Turn";
import { apply, initialState, type HudState } from "./stores/hud";
import { find, render } from "./ui/test/mount";

const LABEL = { en: "Read a file", fr: "Lire un fichier" };

/** An English turn that calls a tool with a label, then one the core only summed up. */
function englishTurn(): HudState {
  const state = initialState();
  const call = (id: string, tool: string, summary: string) => ({ id, pluginId: "jarvis.files", tool, arguments: {}, decision: null, summary });
  const events: Event[] = [
    { type: "turn.started", lang: "en", input: { source: "text", text: "Read my notes" } },
    { type: "tool.call", call: { ...call("a", "files.read", "Read notes.txt"), label: LABEL } },
    { type: "tool.result", result: { callId: "a", content: [], outcome: "done", undo: null, receipt: "Notes read" }, durationMs: 200 },
    { type: "tool.call", call: call("b", "files.list", "List the folder") },
    { type: "turn.delta", text: "Here they are." },
  ];
  events.forEach((event, i) => apply(state, { seq: i + 1, tsMs: i, turnId: "t", event }));
  return state;
}

const lang = (root: ParentNode, selector: string) => find(root, selector).getAttribute("lang");

describe("the language of each passage", () => {
  it("is the text's own when the asked one is missing", () => {
    expect(localizedIn({ en: "Search" }, "fr")).toEqual({ text: "Search", lang: "en" });
    expect(localizedIn(LABEL, "fr")).toEqual({ text: "Lire un fichier", lang: "fr" });
    expect(localizedIn(LABEL, null)).toEqual({ text: "Read a file", lang: "en" });
  });

  it("is the settings' on a suggestion", () => {
    const send = vi.fn<Send>(async () => ({ status: "accepted" }));
    const root = render(Suggestions, { suggestions: [{ id: "plugin:x", text: "What time is it?", lang: "en" }], send });
    expect(lang(root, "button")).toBe("en");
  });

  it("is the settings' on a tool's label, the turn's on the core's words, in the activity and the core", () => {
    const state = englishTurn();
    const { rows } = activityRows(state.turn, "en");
    const root = render(ActivityPanel, { rows, earlier: 0, nowMs: 10_000, still: true });
    expect([...root.querySelectorAll(".label")].map((e) => [e.textContent, e.getAttribute("lang")])).toEqual([
      ["Read a file", "en"],
      ["List the folder", "en"],
    ]);
    const french = activityRows(state.turn, "fr").rows;
    expect(french.map((row) => row.lang)).toEqual(["fr", "en"]);
    expect(coreCenter(state, "thinking").captionLang).toBe("en");
  });

  it("is the turn's on the request, the answer and the receipts, the HUD's on how it ended", () => {
    const state = englishTurn();
    apply(state, {
      seq: 6,
      tsMs: 6,
      turnId: "t",
      event: { type: "turn.ended", status: "interrupted", latency: { firstTokenMs: null, firstWordMs: null, totalMs: 1 }, error: null },
    });
    const root = render(Answer, { turn: state.turn, clock: { now: () => 1e9 } });
    expect(lang(root, ".request p")).toBe("en");
    expect(lang(root, ".text-answer")).toBe("en");
    expect(lang(root, ".receipt span:not(.mark)")).toBe("en");
    expect(lang(root, ".ending")).toBe("fr");
  });

  it("is each turn's in the recent exchanges", () => {
    const root = render(RecentExchanges, {
      exchanges: [{ turnId: "t1", request: "Hello", answer: "Hi.", lang: "en" }],
      currentTurnId: null,
      active: false,
      lastActivityAtMs: null,
      clock: { now: () => 0 },
      topPx: 0,
      maxHeightPx: null,
      onhistory: () => {},
    });
    expect(lang(root, ".request")).toBe("en");
    expect(lang(root, ".answer")).toBe("en");
  });

  it("is the turn's on the card's question", () => {
    const summary = "Delete notes.txt";
    const request: PermissionRequest = {
      plan: {
        id: "p",
        calls: [
          {
            call: { id: "c", pluginId: "jarvis.files", tool: "files.delete", arguments: {}, decision: null, summary },
            summary,
            readOnly: false,
            reason: null,
            needsValidation: true,
            value: null,
            folder: null,
            always: "tool",
            connection: null,
          },
        ],
        announcement: summary,
        untrustedSources: [],
      },
      always: "tool",
      spokenYes: true,
    };
    const root = render(ApprovalCard, { request, lang: "en", listening: false, onanswer: () => {} });
    expect(lang(root, "h2")).toBe("en");
  });

  it("is the turn's on a past action, the settings' on a tool's label alone", () => {
    const turn: Turn = {
      id: "t",
      sessionId: "s",
      input: { source: "text", text: "Read" },
      lang: "en",
      output: "",
      status: "done",
      toolCalls: [
        { id: "a", pluginId: "jarvis.files", tool: "files.read", arguments: {}, decision: "allow", summary: "Read notes.txt" },
        { id: "b", pluginId: "jarvis.files", tool: "files.read", arguments: {}, decision: "allow", summary: null, label: LABEL },
      ],
      toolResults: [],
      latency: null,
      startedAtMs: 0,
      endedAtMs: 1,
    };
    // The HUD is in French here.
    expect(actionsOf(turn).map((a) => [a.text, a.lang])).toEqual([
      ["Read notes.txt", "en"],
      ["Lire un fichier", "fr"],
    ]);
  });
});
