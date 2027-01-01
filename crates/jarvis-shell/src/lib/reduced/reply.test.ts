// @vitest-environment happy-dom
// The reduced window's reply box, mounted in `OrbWindow` on the app's `HudStore`:
// shows the request and received answer in text (voice on or off), handles
// short turns, visibility, snapshots, speech tail after `turn.ended`, closing,
// speech under another id, approval cards, notices, endings, scrolling and focus.
import { flushSync } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";

import { liveProps } from "../fullscreen/answer/test/live.svelte";
import type { Event } from "../protocol/Event";
import type { Feed } from "../protocol/Feed";
import type { PermissionRequest } from "../protocol/PermissionRequest";
import type { TurnStatus } from "../protocol/TurnStatus";
import { HudStore } from "../stores/hud.svelte";
import type { Snapshot } from "../stores/source";
import { texts } from "../texts";
import { find, render } from "../ui/test/mount";
import OrbWindow from "../windows/OrbWindow.svelte";

const feeds = import.meta.glob<Feed>("../protocol/fixtures/feed/*.json", { import: "default", eager: true });

let seq = 0;

function send(store: HudStore, turnId: string | null, event: Event, flush = true): void {
  seq += 1;
  store.receive({ seq, tsMs: seq * 100, turnId, event });
  if (flush) flushSync();
}

function ended(status: TurnStatus): Event {
  return {
    type: "turn.ended",
    status,
    latency: { firstTokenMs: 100, firstWordMs: 200, totalMs: 400 },
    error: status === "failed" ? "boom" : null,
  };
}

function approvalRequest(planId: string): PermissionRequest {
  return {
    plan: {
      id: planId,
      calls: [
        {
          call: {
            id: `call-${planId}`,
            pluginId: "jarvis.notes",
            tool: "notes.add",
            arguments: {},
            decision: null,
            summary: "Ajouter une note",
          },
          summary: "ajouter une note",
          readOnly: false,
          reason: null,
          effect: { changes: true, reversible: true, leaves: false, ask: "never" as const },
          needsValidation: true,
          value: null,
          folder: null,
          always: "tool",
          connection: null,
        },
      ],
      announcement: "",
      untrustedSources: [],
    },
    always: "tool",
    spokenYes: true,
    links: null,
  };
}

function finishedSnapshot(): Snapshot {
  const feed = feeds["../protocol/fixtures/feed/snapshot_mid_turn.json"];
  if (feed?.kind !== "snapshot" || feed.session === null) throw new Error("no snapshot fixture");
  return {
    ...feed,
    missed: 0,
    seq: (seq += 1),
    tsMs: seq * 100,
    status: {
      ...feed.status,
      activeTurn: null,
      speaking: false,
      pendingRequests: [],
    },
    session: {
      ...feed.session,
      turns: feed.session.turns.slice(0, 1),
    },
  };
}

function mountBubble(visible = true): {
  store: HudStore;
  props: { store: HudStore; onopen: () => void; visible: boolean };
  root: HTMLElement;
} {
  const store = new HudStore({ now: () => 0 });
  const props = liveProps({ store, onopen: () => {}, visible });
  const root = render(OrbWindow, props);
  return { store, props, root };
}

function replyOf(root: HTMLElement): HTMLElement | null {
  return root.querySelector<HTMLElement>(".reply");
}

function closeButton(root: HTMLElement): HTMLButtonElement {
  return find<HTMLButtonElement>(root, ".reply button");
}

describe("the reduced window's reply box", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("shows the request then the received answer with the voice on and with it off", () => {
    const { store, root } = mountBubble();
    expect(replyOf(root)).toBeNull();

    // Voice on: text appears as deltas arrive, without waiting for speech pacing.
    send(store, null, { type: "voice.output", enabled: true });
    send(store, "turn-1", {
      type: "turn.started", lang: "fr",
      input: { source: "voice", text: "Quel temps fait-il ?", lang: "fr" },
    });
    expect(find(root, ".reply .request").textContent).toBe("« Quel temps fait-il ? »");
    expect(root.querySelector(".reply .answer")).toBeNull();

    send(store, "turn-1", { type: "turn.delta", text: "Il fait **beau** " });
    send(store, "turn-1", { type: "turn.delta", text: "aujourd'hui." });
    expect(find(root, ".reply .answer").textContent).toBe("Il fait beau aujourd'hui.");
    send(store, "turn-1", ended("done"));
    expect(find(root, ".reply .answer").textContent).toBe("Il fait beau aujourd'hui.");

    // Voice off: same immediate display for the next turn.
    send(store, null, { type: "voice.output", enabled: false });
    send(store, "turn-2", {
      type: "turn.started", lang: "fr",
      input: { source: "voice", text: "Et demain ?", lang: "fr" },
    });
    expect(find(root, ".reply .request").textContent).toBe("« Et demain ? »");
    send(store, "turn-2", { type: "turn.delta", text: "Pluie prévue." });
    send(store, "turn-2", ended("done"));
    expect(find(root, ".reply .answer").textContent).toBe("Pluie prévue.");
  });

  it("names the files of a request, sent with words or alone, before any answer", () => {
    const { store, root } = mountBubble();
    const asked = (turnId: string, text: string) =>
      send(store, turnId, {
        type: "turn.started", lang: "fr",
        input: { source: "text", text, attachments: ["/docs/cours.txt"] },
      });
    const request = () => find<HTMLElement>(root, ".reply .request");

    asked("turn-1", "Résume");
    expect(request().textContent).toContain("« Résume »");
    expect(find(request(), "li").textContent?.trim()).toBe("cours.txt");
    send(store, "turn-1", ended("done"));

    asked("turn-2", "");
    expect(request().textContent).not.toContain("«");
    expect(find(request(), "li").textContent?.trim()).toBe("cours.txt");
    expect(root.querySelector(".reply .answer")).toBeNull();
  });

  it("keeps a short turn that starts and finishes in the same synchronous batch", () => {
    const { store, root } = mountBubble();
    send(
      store,
      "turn-short",
      { type: "turn.started", lang: "fr", input: { source: "voice", text: "Bonjour", lang: "fr" } },
      false,
    );
    send(store, "turn-short", { type: "turn.delta", text: "Salut." }, false);
    send(store, "turn-short", ended("done"), false);
    flushSync();

    expect(find(root, ".reply .request").textContent).toBe("« Bonjour »");
    expect(find(root, ".reply .answer").textContent).toBe("Salut.");
  });

  it("shows nothing for a turn that finished while the bubble was hidden, even after reducing", () => {
    const { store, props, root } = mountBubble(false);
    send(store, "turn-old", {
      type: "turn.started", lang: "fr",
      input: { source: "voice", text: "Déjà lu", lang: "fr" },
    });
    send(store, "turn-old", { type: "turn.delta", text: "Réponse déjà lue en plein écran." });
    send(store, "turn-old", ended("done"));

    props.visible = true;
    flushSync();
    expect(replyOf(root)).toBeNull();
  });

  it("shows nothing for a snapshot whose last turn is already finished", () => {
    const { store, root } = mountBubble();
    store.reload(finishedSnapshot());
    flushSync();
    expect(replyOf(root)).toBeNull();
  });

  it("shows a turn that already ended when reducing while Jarvis is still speaking it", () => {
    const { store, props, root } = mountBubble(false);
    send(store, "turn-voice", {
      type: "turn.started", lang: "fr",
      input: { source: "voice", text: "Résume", lang: "fr" },
    });
    send(store, "turn-voice", { type: "turn.delta", text: "Voici le résumé." });
    send(store, "turn-voice", { type: "speech.state", speaking: true });
    send(store, "turn-voice", ended("done"));

    props.visible = true;
    flushSync();
    expect(find(root, ".reply .request").textContent).toBe("« Résume »");
    expect(find(root, ".reply .answer").textContent).toBe("Voici le résumé.");

    // Stays visible once the voice finishes speaking.
    send(store, "turn-voice", { type: "speech.state", speaking: false });
    expect(find(root, ".reply .answer").textContent).toBe("Voici le résumé.");
  });

  it("stays closed after « Fermer » during a running turn, even as later deltas arrive", () => {
    const { store, root } = mountBubble();
    send(store, "turn-1", {
      type: "turn.started", lang: "fr",
      input: { source: "voice", text: "Raconte", lang: "fr" },
    });
    send(store, "turn-1", { type: "turn.delta", text: "Début" });
    expect(closeButton(root).textContent?.trim()).toBe(texts.popups.close);

    closeButton(root).click();
    flushSync();
    expect(replyOf(root)).toBeNull();

    // Later pieces, speech of the same turn, and turn end never reopen it.
    send(store, "turn-1", { type: "turn.delta", text: " et suite." });
    send(store, "turn-1", { type: "speech.state", speaking: true });
    send(store, "turn-1", ended("done"));
    expect(replyOf(root)).toBeNull();
  });

  it("reopens on speech under another id, but never on a voice test", () => {
    const { store, root } = mountBubble();
    send(store, "turn-1", {
      type: "turn.started", lang: "fr",
      input: { source: "voice", text: "Quelle heure ?", lang: "fr" },
    });
    send(store, "turn-1", { type: "turn.delta", text: "Il est 10 h." });
    send(store, "turn-1", ended("done"));

    closeButton(root).click();
    flushSync();
    expect(replyOf(root)).toBeNull();

    // A voice test publishes `turnId: null` and must not reopen the reply.
    send(store, null, { type: "speech.state", speaking: true });
    expect(replyOf(root)).toBeNull();
    send(store, null, { type: "speech.state", speaking: false });

    send(store, "speech-9", { type: "speech.state", speaking: true });
    expect(find(root, ".reply .answer").textContent).toBe("Il est 10 h.");
    send(store, "speech-9", { type: "speech.state", speaking: false });
    expect(find(root, ".reply .answer").textContent).toBe("Il est 10 h.");
  });

  it("hides while an approval card is open and comes back once decided", () => {
    const { store, root } = mountBubble();
    send(store, "turn-1", {
      type: "turn.started", lang: "fr",
      input: { source: "voice", text: "Ajoute une note", lang: "fr" },
    });
    expect(replyOf(root)).not.toBeNull();

    send(store, "turn-1", { type: "permission.request", request: approvalRequest("plan-1") });
    expect(replyOf(root)).toBeNull();

    send(store, "turn-1", {
      type: "permission.decision",
      planId: "plan-1",
      decision: "allow_once",
      rejected: [],
    });
    expect(find(root, ".reply .request").textContent).toBe("« Ajoute une note »");
  });

  it("replaces the current or closed reply when the next turn starts", () => {
    const { store, root } = mountBubble();
    send(store, "turn-1", {
      type: "turn.started", lang: "fr",
      input: { source: "voice", text: "Première question", lang: "fr" },
    });
    send(store, "turn-1", { type: "turn.delta", text: "Première réponse." });
    send(store, "turn-1", ended("done"));
    closeButton(root).click();
    flushSync();
    expect(replyOf(root)).toBeNull();

    send(store, "turn-2", {
      type: "turn.started", lang: "fr",
      input: { source: "voice", text: "Deuxième question", lang: "fr" },
    });
    send(store, "turn-2", { type: "turn.delta", text: "Deuxième réponse." });
    expect(find(root, ".reply .request").textContent).toBe("« Deuxième question »");
    expect(find(root, ".reply .answer").textContent).toBe("Deuxième réponse.");
  });

  it("omits the request for a notice turn, shows nothing when empty, and reports stopped or failed endings", () => {
    const { store, root } = mountBubble();
    send(store, "turn-notice", {
      type: "turn.started", lang: "fr",
      input: { source: "notice", pluginId: null, text: "Rappel" },
    });
    expect(replyOf(root)).toBeNull();

    send(store, "turn-notice", { type: "turn.delta", text: "Il est temps de partir." });
    expect(root.querySelector(".reply .request")).toBeNull();
    expect(find(root, ".reply .answer").textContent).toBe("Il est temps de partir.");
    expect(find(root, '.reply [role="status"]').textContent).toBe("");

    send(store, "turn-notice", ended("interrupted"));
    expect(find(root, '.reply [role="status"]').textContent).toBe(texts.answer.interrupted);
    expect(replyOf(root)?.classList.contains("failed")).toBe(false);

    send(store, "turn-fail", {
      type: "turn.started", lang: "fr",
      input: { source: "notice", pluginId: null, text: "Autre" },
    });
    send(store, "turn-fail", ended("failed"));
    expect(find(root, '.reply [role="status"]').textContent).toBe(texts.answer.failed);
    expect(replyOf(root)?.classList.contains("failed")).toBe(true);
  });

  it("forgets kept and closed turns when the bubble hides", () => {
    const { store, props, root } = mountBubble();
    send(store, "turn-1", {
      type: "turn.started", lang: "fr",
      input: { source: "voice", text: "Question", lang: "fr" },
    });
    send(store, "turn-1", { type: "turn.delta", text: "Réponse." });
    send(store, "turn-1", ended("done"));
    expect(replyOf(root)).not.toBeNull();

    props.visible = false;
    flushSync();
    props.visible = true;
    flushSync();
    expect(replyOf(root)).toBeNull();
  });

  it("never steals focus, and cuts a long answer until « Lire en entier » shows it whole", async () => {
    const { store, root } = mountBubble();
    const orb = find<HTMLButtonElement>(root, "button.orb");
    orb.focus();

    send(store, "turn-long", {
      type: "turn.started", lang: "fr",
      input: { source: "voice", text: "Une longue demande", lang: "fr" },
    });
    send(store, "turn-long", { type: "turn.delta", text: "a".repeat(260) });
    expect(document.activeElement).toBe(orb);
    expect(find(root, ".reply .answer").textContent).toBe("a".repeat(260));
    expect(root.querySelector(".reply .read-all")).toBeNull();

    const request = find<HTMLElement>(root, ".reply .request");
    expect(request.tabIndex).toBe(-1);
    Object.defineProperties(request, {
      scrollHeight: { value: 120, configurable: true },
      clientHeight: { value: 40, configurable: true },
      scrollTop: { value: 0, configurable: true, writable: true },
    });
    request.dispatchEvent(new Event("scroll"));
    flushSync();
    expect(request.tabIndex).toBe(0);

    send(store, "turn-long", { type: "turn.delta", text: "fin" });
    const answer = find<HTMLElement>(root, ".reply .answer");
    expect(answer.textContent).toBe(`${"a".repeat(260)}…`);
    const body = find<HTMLElement>(root, ".reply .body");
    expect(body.tabIndex).toBe(-1);
    // The cut answer may already overflow a low screen: the keyboard reaches it.
    Object.defineProperties(body, {
      scrollHeight: { value: 300, configurable: true },
      clientHeight: { value: 100, configurable: true },
      scrollTop: { value: 0, configurable: true, writable: true },
    });
    body.dispatchEvent(new Event("scroll"));
    flushSync();
    expect(body.tabIndex).toBe(0);

    find<HTMLButtonElement>(root, ".reply .read-all").click();
    flushSync();
    expect(answer.textContent).toBe(`${"a".repeat(260)}fin`);
    expect(root.querySelector(".reply .read-all")).toBeNull();
    await vi.waitFor(() => expect(document.activeElement).toBe(body));
  });

  it("keeps the focus in the reply when only receipts are read whole", async () => {
    const { store, root } = mountBubble();
    send(store, "turn-done", {
      type: "turn.started", lang: "fr",
      input: { source: "voice", text: "Note trois choses", lang: "fr" },
    });
    for (const callId of ["a", "b", "c"]) {
      send(store, "turn-done", {
        type: "tool.result",
        result: { callId, content: [], outcome: "done", undo: null, receipt: `Note ${callId}` },
        durationMs: 20,
      });
    }
    find<HTMLButtonElement>(root, ".reply .read-all").click();
    flushSync();
    await vi.waitFor(() => expect(document.activeElement).toBe(find(root, ".reply .body")));
  });

  it("shows the receipt of each action under the answer", () => {
    const { store, root } = mountBubble();
    send(store, "turn-done", {
      type: "turn.started", lang: "fr",
      input: { source: "voice", text: "Note le lait", lang: "fr" },
    });
    send(store, "turn-done", {
      type: "tool.result",
      result: { callId: "a", content: [], outcome: "done", undo: null, receipt: "Note ajoutée" },
      durationMs: 20,
    });
    expect(find(root, ".reply .receipts").textContent).toContain("Note ajoutée");
  });

  it("stops observing a paragraph that leaves the page", () => {
    // A browser refuses to observe anything but an element; happy-dom does not.
    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe(target: unknown): void {
          if (!(target instanceof Element)) throw new TypeError("parameter 1 is not of type 'Element'");
        }
        disconnect(): void {}
      },
    );
    const { store, root } = mountBubble();
    send(store, "turn-1", {
      type: "turn.started", lang: "fr",
      input: { source: "voice", text: "Question", lang: "fr" },
    });
    send(store, "turn-1", { type: "turn.delta", text: "Réponse." });
    send(store, "turn-1", ended("done"));

    // The next turn has neither a request nor an answer yet: both paragraphs go.
    send(store, "turn-2", {
      type: "turn.started", lang: "fr",
      input: { source: "notice", pluginId: null, text: "Rappel" },
    });
    expect(replyOf(root)).toBeNull();
  });

  it("does not reopen a turn without text on speech under another id", () => {
    const { store, root } = mountBubble();
    send(store, "turn-1", {
      type: "turn.started", lang: "fr",
      input: { source: "voice", text: "Quelle heure ?", lang: "fr" },
    });
    send(store, "turn-1", { type: "turn.delta", text: "Il est 10 h." });
    send(store, "turn-1", ended("done"));
    send(store, "turn-2", {
      type: "turn.started", lang: "fr",
      input: { source: "voice", text: "Et la météo ?", lang: "fr" },
    });
    send(store, "turn-2", ended("failed"));
    closeButton(root).click();
    flushSync();

    send(store, "speech-9", { type: "speech.state", speaking: true });
    expect(replyOf(root)).toBeNull();
  });

  it("drops the blank lines around an answer", () => {
    const { store, root } = mountBubble();
    send(store, "turn-1", {
      type: "turn.started", lang: "fr",
      input: { source: "voice", text: "Météo ?", lang: "fr" },
    });
    send(store, "turn-1", { type: "turn.delta", text: "\n\nIl fait beau.\n" });
    expect(find(root, ".reply .answer").textContent).toBe("Il fait beau.");
  });

  it("gives the focus to the orb once « Fermer » is pressed", () => {
    const { store, root } = mountBubble();
    send(store, "turn-1", {
      type: "turn.started", lang: "fr",
      input: { source: "voice", text: "Question", lang: "fr" },
    });
    closeButton(root).focus();
    closeButton(root).click();
    flushSync();
    expect(document.activeElement).toBe(find(root, "button.orb"));
  });
});
