// @vitest-environment happy-dom
// The approval card in place: it opens on `permission.request`, closes on
// `permission.decision` only, offers the answers the core takes, and sends
// `permission.decide`.
import { flushSync, mount, unmount } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import { loadFixture } from "../demo/fixtures";
import type { Command } from "../protocol/Command";
import type { EventEnvelope } from "../protocol/EventEnvelope";
import { HudStore } from "../stores/hud.svelte";
import { settings } from "../stores/test/settings";
import { texts } from "../texts";
import { find, render, text } from "../ui/test/mount";
import { AT_REST } from "../popups/motion";
import PopupFrame from "../popups/PopupFrame.svelte";
import dialogSource from "../ui/Dialog.svelte?raw";
import fullscreenSource from "../screens/Fullscreen.svelte?raw";
import waitingSource from "../screens/Waiting.svelte?raw";
import tokens from "../design/tokens.css?raw";
import Approval from "./Approval.svelte";
import { ENTER_MS, LEAVE_MS, progress } from "./card";

/** A store fed by `fixture` up to `atMs` after its first event, on a clock stopped there. */
async function replayed(fixture: string, atMs: number) {
  const events = (await loadFixture(fixture)) ?? [];
  const clock = { now: () => events[0].tsMs + atMs };
  const store = new HudStore(clock);
  const rest: EventEnvelope[] = [];
  for (const e of events) (e.tsMs - events[0].tsMs <= atMs ? store.receive(e) : rest.push(e));
  /** Applies the next events up to `toMs`, the clock moved there. */
  const advance = (toMs: number) => {
    clock.now = () => events[0].tsMs + toMs;
    while (rest.length > 0 && rest[0].tsMs - events[0].tsMs <= toMs) store.receive(rest.shift()!);
    flushSync();
  };
  return { store, advance };
}

function sender(): { send: Send; sent: Command[] } {
  const sent: Command[] = [];
  return { sent, send: vi.fn(async (command: Command) => (sent.push(command), { status: "accepted" as const })) };
}

afterEach(() => vi.restoreAllMocks());

const buttons = (root: HTMLElement) => [...root.querySelectorAll("button")].map((b) => b.textContent?.trim());

describe("the approval card", () => {
  it("is not shown before a card is asked, opens on the request and takes the focus", async () => {
    const { store, advance } = await replayed("permission_command", 1_000);
    const root = render(Approval, { store, send: sender().send });
    expect(root.querySelector("[role=dialog]")).toBeNull();

    advance(3_000);
    const dialog = find(root, "[role=dialog]");
    expect(document.activeElement).toBe(dialog);
    expect(dialog.textContent).toContain("Jarvis attend ta réponse");
    expect(find(root, "h2").textContent).toBe("Lancer npm test dans projets\\api ?");
    expect(find(root, ".value").textContent).toBe("npm test -- --timeout=20000");
    expect(find(root, ".folder").textContent).toContain("C:\\Users\\me\\projets\\api");
  });

  it("opens at once when the core asks for less motion", async () => {
    const { store, advance } = await replayed("permission_command", 1_000);
    store.state.settings = settings({ reducedMotion: true });
    const root = render(Approval, { store, send: sender().send });
    // 45 ms after the card was asked, its entry would only have begun.
    advance(1_950);
    expect(Number(find(root, "[role=dialog]").style.opacity)).toBe(1);
  });

  it("stays open after a click, and closes on the core's decision only", async () => {
    const { store, advance } = await replayed("permission_command", 3_000);
    const { send, sent } = sender();
    const root = render(Approval, { store, send });
    find(root, "button").click();
    await vi.waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0]).toEqual({ type: "permission.decide", planId: "plan-6", decision: "allow_once", rejected: [] });
    // Taken: the card waits for the decision, its buttons idle but keep the focus.
    await vi.waitFor(() => expect(find<HTMLButtonElement>(root, "button").getAttribute("aria-disabled")).toBe("true"));
    expect(find<HTMLButtonElement>(root, "button").disabled).toBe(false);
    expect(root.querySelector("[role=dialog]")).not.toBeNull();

    // The stream's `permission.decision` comes 3.2 s after the card.
    advance(5_150);
    expect(root.querySelector("[role=dialog]")).not.toBeNull();
    advance(6_000);
    expect(root.querySelector("[role=dialog]")).toBeNull();
  });

  it("closes a card when its turn ends while it waits", () => {
    const store = new HudStore({ now: () => 0 });
    const root = render(Approval, { store, send: sender().send });
    const plan = { id: "plan-end", calls: [], announcement: "", untrustedSources: [] };
    const receive = (seq: number, event: EventEnvelope["event"]) =>
      store.receive({ seq, tsMs: seq, turnId: "turn-1", event });
    receive(1, { type: "turn.started", lang: "fr", input: { source: "text", text: "x" } });
    receive(2, { type: "tool.plan", plan });
    receive(3, { type: "permission.request", request: { plan, always: "never", spokenYes: true, links: null } });
    flushSync();
    expect(find(root, "[role=dialog]")).not.toBeNull();

    receive(4, {
      type: "turn.ended",
      status: "interrupted",
      latency: { firstTokenMs: null, firstWordMs: null, totalMs: 0 },
      error: null,
    });
    flushSync();
    expect(root.querySelector("[role=dialog]")).toBeNull();
  });

  it("offers to link an account with « Lier ma boîte » and « Pas maintenant »", async () => {
    const gives = "Je pourrai lire tes mails et écrire des brouillons.";
    const { store } = await replayed("permission_command", 3_000);
    const request = store.state.turn!.permission!;
    const [planned] = request.plan.calls;
    const call = { ...planned.call, pluginId: "jarvis.core", tool: "connections.link", arguments: { account: "gmail" } };
    call.summary = "Lier ta boîte Gmail";
    const plan = { ...request.plan, id: "plan-link", calls: [{ ...planned, call, value: gives, folder: null }] };
    const card = {
      plan,
      always: "never" as const,
      spokenYes: true,
      links: { en: "Link my mailbox", fr: "Lier ma boîte" },
    };
    store.receive({ seq: 9_000, tsMs: 9_000, turnId: "turn-link", event: { type: "turn.started", lang: "fr", input: { source: "text", text: "Lis mes mails" } } });
    store.receive({ seq: 9_001, tsMs: 9_001, turnId: "turn-link", event: { type: "permission.request", request: card } });
    const { send, sent } = sender();
    const root = render(Approval, { store, send });
    expect(find(root, "h2").textContent).toBe("Lier ta boîte Gmail ?");
    expect(find(root, ".gives").textContent).toBe(gives);
    expect(root.querySelector("code")).toBeNull();
    expect(buttons(root)).toEqual(["Lier ma boîte", "Pas maintenant"]);
    find(root, "button").click();
    await vi.waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0]).toMatchObject({ planId: "plan-link", decision: "allow_once" });
  });

  /** A card asking to add a server a search of the turn found. */
  function connectionProposal(official: boolean) {
    return {
      service: "Notion",
      server: {
        url: "https://mcp.notion.com/mcp",
        publisher: official ? "notion.com" : "carnet.example",
        origin: "registry" as const,
        official,
      },
    };
  }

  it("shows the server a search found and adds it only on a click", async () => {
    const connection = connectionProposal(true);
    const { store } = await replayed("permission_command", 3_000);
    const request = store.state.turn!.permission!;
    const [planned] = request.plan.calls;
    const call = {
      ...planned.call,
      pluginId: "jarvis.core",
      tool: "connections.add",
      arguments: { url: connection.server.url },
    };
    call.summary = "Ajouter la connexion Notion";
    const plan = {
      ...request.plan,
      id: "plan-find",
      calls: [
        {
          ...planned,
          call,
          summary: "Ajouter la connexion Notion",
          reason: "sensitive_setting" as const,
          value: connection.server.url,
          folder: null,
          always: "never" as const,
          connection,
        },
      ],
    };
    const card = { plan, always: "never" as const, spokenYes: false, links: null };
    store.receive({
      seq: 9_000,
      tsMs: 9_000,
      turnId: "turn-find",
      event: { type: "turn.started", lang: "fr", input: { source: "text", text: "Connecte-toi à Notion" } },
    });
    store.receive({
      seq: 9_001,
      tsMs: 9_001,
      turnId: "turn-find",
      event: { type: "permission.request", request: card },
    });
    const { send, sent } = sender();
    const root = render(Approval, { store, send });
    expect(find(root, "h2").textContent).toBe("Notion");
    expect(root.textContent).toContain("https://mcp.notion.com/mcp");
    expect(root.textContent).toContain(texts.connections.dialog.official);
    expect(root.textContent).toContain(texts.connections.dialog.origins.registry);
    expect(root.textContent).toContain(texts.connections.dialog.yourAccount("Notion"));
    expect(find(root, ".gives").textContent).toBe(texts.connections.dialog.opensText);
    expect(buttons(root)).toEqual([texts.approval.addConnection, texts.approval.no]);
    const dialog = find(root, "[role=dialog]");
    dialog.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    expect(sent).toEqual([]);
    find(root, "button").click();
    await vi.waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0]).toMatchObject({ planId: "plan-find", decision: "allow_once" });
  });

  it("warns of an unofficial server and offers « Ajouter quand même »", async () => {
    const connection = connectionProposal(false);
    const { store } = await replayed("permission_command", 3_000);
    const request = store.state.turn!.permission!;
    const [planned] = request.plan.calls;
    const call = {
      ...planned.call,
      pluginId: "jarvis.core",
      tool: "connections.add",
      arguments: { url: connection.server.url },
    };
    call.summary = "Ajouter la connexion Notion";
    const plan = {
      ...request.plan,
      id: "plan-unofficial",
      calls: [
        {
          ...planned,
          call,
          summary: "Ajouter la connexion Notion",
          reason: "sensitive_setting" as const,
          value: connection.server.url,
          folder: null,
          always: "never" as const,
          connection,
        },
      ],
    };
    const card = { plan, always: "never" as const, spokenYes: false, links: null };
    store.receive({
      seq: 9_100,
      tsMs: 9_100,
      turnId: "turn-unofficial",
      event: { type: "turn.started", lang: "fr", input: { source: "text", text: "Connecte-toi à Notion" } },
    });
    store.receive({
      seq: 9_101,
      tsMs: 9_101,
      turnId: "turn-unofficial",
      event: { type: "permission.request", request: card },
    });
    const root = render(Approval, { store, send: sender().send });
    expect(root.textContent).toContain(texts.connections.dialog.unofficial);
    expect(find(root, ".connection-warning").textContent).toContain(texts.connections.dialog.beforeContinuing);
    expect(find(root, ".connection-warning").textContent).toContain(texts.connections.dialog.unofficialAdvice);
    expect(root.textContent).toContain(texts.connections.dialog.unknownSignIn);
    expect(buttons(root)).toEqual([texts.approval.addConnectionAnyway, texts.approval.no]);
  });

  it("offers « always » for the whole tool, never after text from outside", async () => {
    const always = ["Lancer", "Non", "Toujours pour cet outil"];
    const command = await replayed("permission_command", 3_000);
    expect(buttons(render(Approval, { store: command.store, send: sender().send }))).toEqual(always);
    const mail = await replayed("permission_untrusted", 3_000);
    expect(buttons(render(Approval, { store: mail.store, send: sender().send }))).toEqual(["Lancer", "Non"]);
    const deletion = await replayed("permission_ask", 1_000);
    expect(buttons(render(Approval, { store: deletion.store, send: sender().send }))).toEqual(always);
  });

  it("explains a forced confirmation for an identifier from an earlier request", async () => {
    const { store } = await replayed("permission_ask", 1_000);
    const request = store.state.turn!.permission!;
    const [planned] = request.plan.calls;
    const plan = {
      ...request.plan,
      id: "plan-earlier",
      calls: [{ ...planned, reason: "earlier_id" as const, always: "never" as const }],
    };
    const card = { ...request, plan, always: "never" as const };
    store.receive({
      seq: 9_200,
      tsMs: 9_200,
      turnId: "turn-earlier",
      event: { type: "turn.started", lang: "fr", input: { source: "text", text: "Décale le rappel" } },
    });
    store.receive({
      seq: 9_201,
      tsMs: 9_201,
      turnId: "turn-earlier",
      event: { type: "permission.request", request: card },
    });
    const root = render(Approval, { store, send: sender().send });
    expect(find(root, ".earlier-id").textContent).toBe(texts.approval.earlierId);
    expect(buttons(root)).toEqual(["Lancer", "Non"]);
  });

  it("warns of the text from outside the step may come from, and offers a spoken « non » only", async () => {
    const { store } = await replayed("permission_untrusted", 3_000);
    const root = render(Approval, { store, send: sender().send });
    expect(find(root, "[role=note]").textContent).toContain("Cette étape suit « Lire un mail » :");
    expect(root.textContent).toContain("dire « non » ; « oui » se donne ici");
  });

  it("says a spoken answer works only while the voice listens", async () => {
    const listening = render(Approval, { store: (await replayed("permission_command", 3_000)).store, send: sender().send });
    expect(listening.textContent).toContain("Tu peux aussi répondre « oui » ou « non » à voix haute.");
    const deaf = render(Approval, { store: (await replayed("permission_ask", 1_000)).store, send: sender().send });
    expect(find(deaf, "[role=dialog]")).toBeTruthy();
    expect(deaf.textContent).not.toContain("à voix haute");
  });

  it("answers « Non » on Escape and leaves Enter alone on a risky step", async () => {
    const { store } = await replayed("permission_command", 3_000);
    const { send, sent } = sender();
    const dialog = find(render(Approval, { store, send }), "[role=dialog]");
    dialog.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    const escape = new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
    dialog.dispatchEvent(escape);
    await vi.waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0]).toMatchObject({ decision: "deny" });
    // The full screen does not take the same Escape to reduce itself.
    expect(escape.defaultPrevented).toBe(true);
    // Nor once the answer is on its way, and nothing more is sent.
    await vi.waitFor(() => expect(find<HTMLButtonElement>(dialog, "button").getAttribute("aria-disabled")).toBe("true"));
    const again = new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
    dialog.dispatchEvent(again);
    expect(again.defaultPrevented).toBe(true);
    expect(sent).toHaveLength(1);
  });

  const web = () =>
    render(PopupFrame, { placement: "center", title: "Web", motion: AT_REST, onclose: () => {}, children: text("x") });

  /** Records how each dialog is opened, and where the focus was asked for, in order. */
  function openings(): string[] {
    const log: string[] = [];
    const { show, showModal } = HTMLDialogElement.prototype;
    const { focus } = HTMLElement.prototype;
    vi.spyOn(HTMLDialogElement.prototype, "showModal").mockImplementation(function (this: HTMLDialogElement) {
      log.push("modal");
      showModal.call(this);
    });
    vi.spyOn(HTMLDialogElement.prototype, "show").mockImplementation(function (this: HTMLDialogElement) {
      log.push("beside");
      show.call(this);
    });
    vi.spyOn(HTMLElement.prototype, "focus").mockImplementation(function (this: HTMLElement, options) {
      if (this.classList.contains("card")) log.push("card");
      focus.call(this, options);
    });
    return log;
  }

  it("makes an open centred popup non-modal before it takes the focus, then modal again", async () => {
    const log = openings();
    const { store, advance } = await replayed("permission_command", 1_000);
    const popup = web();
    const root = render(Approval, { store, send: sender().send });
    advance(3_000);
    // A modal dialog leaves the card inert: it must be gone first.
    expect(log).toEqual(["modal", "beside", "card"]);
    expect(document.activeElement).toBe(find(root, "[role=dialog]"));
    expect(find<HTMLDialogElement>(popup, "dialog").open).toBe(true);
    advance(6_000);
    expect(log).toEqual(["modal", "beside", "card", "modal"]);
    expect(document.activeElement).toBe(find(popup, "h2"));
  });

  it("keeps the focus when a popup opens while it waits, which is not modal", async () => {
    const log = openings();
    const { store, advance } = await replayed("permission_command", 1_000);
    const root = render(Approval, { store, send: sender().send });
    advance(3_000);
    web();
    // `show` moves the focus in a browser: the card asks for it again.
    expect(log).toEqual(["card", "beside", "card"]);
    expect(document.activeElement).toBe(find(root, "[role=dialog]"));
  });

  function button(parent: Element = document.body): HTMLButtonElement {
    const element = document.createElement("button");
    parent.append(element);
    element.focus();
    return element;
  }

  it("gives a popup opened from the page the focus while it waits", async () => {
    const { store, advance } = await replayed("permission_command", 1_000);
    render(Approval, { store, send: sender().send });
    advance(3_000);
    button();
    const popup = web();
    expect(document.activeElement).toBe(find(popup, "h2"));
  });

  it("keeps the user's place inside the popup once it leaves", async () => {
    const { store, advance } = await replayed("permission_command", 1_000);
    const popup = web();
    const source = button(find(popup, "dialog"));
    render(Approval, { store, send: sender().send });
    advance(3_000);
    advance(6_000);
    expect(document.activeElement).toBe(source);
  });

  it("closes a popup opened while it waited back to where the card sent the focus", async () => {
    const { store, advance } = await replayed("permission_command", 1_000);
    const elsewhere = button();
    render(Approval, { store, send: sender().send });
    advance(3_000);
    const target = document.createElement("div");
    document.body.append(target);
    const popup = mount(PopupFrame, {
      target,
      props: { placement: "center", title: "Web", motion: AT_REST, onclose: () => {}, children: text("x") },
    });
    flushSync();
    advance(6_000);
    void unmount(popup);
    flushSync();
    expect(document.activeElement).toBe(elsewhere);
  });

  it("keeps a popup's way back when the user moved the focus while it waited", async () => {
    const { store, advance } = await replayed("permission_command", 1_000);
    const opener = button();
    const target = document.createElement("div");
    document.body.append(target);
    const popup = mount(PopupFrame, {
      target,
      props: { placement: "center", title: "Web", motion: AT_REST, onclose: () => {}, children: text("x") },
    });
    flushSync();
    render(Approval, { store, send: sender().send });
    advance(3_000);
    const passing = button();
    advance(6_000);
    passing.remove();
    void unmount(popup);
    flushSync();
    expect(document.activeElement).toBe(opener);
  });

  it("is drawn over a popup that stood aside, on every screen", () => {
    // happy-dom paints nothing: the layers are read in the styles.
    const value = (name: string) => Number(new RegExp(`--${name}:\\s*(-?\\d+);`).exec(tokens)?.[1]);
    const layer = (source: string, selector: string) => {
      const token = source.split(`\n  ${selector} {`)[1]?.split("}")[0].match(/z-index: var\((--[a-z-]+)\);/)?.[1];
      return token === undefined ? NaN : value(token.slice(2));
    };
    const popup = layer(dialogSource, ":where(.modal)");
    expect(popup).toBeGreaterThan(0);
    expect(layer(fullscreenSource, ".approval")).toBeGreaterThan(popup);
    // Same layer, later in the page: the notices are drawn over the card.
    expect(layer(fullscreenSource, ":global(body:not(:has(dialog.center))) .approval:not(:empty) ~ .notices")).toBe(layer(fullscreenSource, ".approval"));
    expect(layer(waitingSource, ".bottom:has(.approval:not(:empty))")).toBeGreaterThan(popup);
  });

  it("gives the focus back where it was once the card leaves", async () => {
    const { store, advance } = await replayed("permission_command", 1_000);
    const elsewhere = document.createElement("button");
    document.body.append(elsewhere);
    elsewhere.focus();
    const root = render(Approval, { store, send: sender().send });
    advance(3_000);
    expect(document.activeElement).toBe(find(root, "[role=dialog]"));
    advance(6_000);
    expect(root.querySelector("[role=dialog]")).toBeNull();
    expect(document.activeElement).toBe(elsewhere);
  });

  it("leaves the focus where the user moved it while the card was open", async () => {
    const { store, advance } = await replayed("permission_command", 1_000);
    const root = render(Approval, { store, send: sender().send });
    advance(3_000);
    // The user went to the keyboard entry while the card waited.
    const elsewhere = document.createElement("button");
    document.body.append(elsewhere);
    elsewhere.focus();
    advance(6_000);
    expect(root.querySelector("[role=dialog]")).toBeNull();
    expect(document.activeElement).toBe(elsewhere);
  });

  it("shows why the core did not take the answer, and lets the user answer again", async () => {
    const { store } = await replayed("permission_command", 3_000);
    const send: Send = async () => ({ status: "rejected", error: { code: "unknown_plan", planId: "plan-6" } });
    const root = render(Approval, { store, send });
    find(root, "button").click();
    await vi.waitFor(() => expect(find(root, "[role=alert]").textContent).toBe(texts.approval.refused));
    expect(find<HTMLButtonElement>(root, "button").getAttribute("aria-disabled")).not.toBe("true");
  });

  /** A card asked at 1 000 ms and answered 100 ms later, during its entry. */
  async function answeredWhileEntering(reducedMotion: boolean) {
    let now = 1_000;
    const store = new HudStore({ now: () => now });
    store.state.settings = settings({ reducedMotion });
    const root = render(Approval, { store, send: sender().send });
    const plan = { id: "plan-quick", calls: [], announcement: "", untrustedSources: [] };
    const receive = (seq: number, event: EventEnvelope["event"]) =>
      store.receive({ seq, tsMs: now, turnId: "turn-1", event });
    receive(1, { type: "turn.started", lang: "fr", input: { source: "text", text: "x" } });
    receive(2, { type: "permission.request", request: { plan, always: "never", spokenYes: true, links: null } });
    flushSync();
    expect(find(root, "[role=dialog]")).not.toBeNull();
    now = 1_100;
    receive(3, { type: "permission.decision", planId: plan.id, decision: "deny", rejected: [] });
    flushSync();
    const leave = () => {
      now = 1_100 + LEAVE_MS;
    };
    return { root, leave };
  }

  it("leaves from the opacity it had reached when answered during its entry", async () => {
    const { root, leave } = await answeredWhileEntering(false);
    const opacity = Number(find(root, "[role=dialog]").style.opacity);
    expect(opacity).toBeCloseTo(progress(1_100, 1_000, ENTER_MS), 10);
    expect(opacity).toBeLessThan(1);
    leave();
    await vi.waitFor(() => expect(root.querySelector("[role=dialog]")).toBeNull());
  });

  it("is gone at once when answered during its entry with less motion", async () => {
    const { root } = await answeredWhileEntering(true);
    expect(root.querySelector("[role=dialog]")).toBeNull();
  });

  /** A non-risky card (Enter runs it when focused), opened on a fresh store. */
  function openSafeCard(planId = "plan-safe") {
    const store = new HudStore({ now: () => 0 });
    store.state.settings = settings({ reducedMotion: true });
    const plan = {
      id: planId,
      calls: [
        {
          call: {
            id: "call-1",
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
          always: "tool" as const,
          connection: null,
        },
      ],
      announcement: "",
      untrustedSources: [],
    };
    const open = () => {
      store.receive({ seq: 1, tsMs: 0, turnId: "turn-1", event: { type: "turn.started", lang: "fr", input: { source: "text", text: "x" } } });
      store.receive({
        seq: 2,
        tsMs: 1,
        turnId: "turn-1",
        event: { type: "permission.request", request: { plan, always: "tool", spokenYes: true, links: null } },
      });
      flushSync();
    };
    const close = () => {
      store.receive({
        seq: 3,
        tsMs: 2,
        turnId: "turn-1",
        event: { type: "permission.decision", planId, decision: "deny", rejected: [] },
      });
      flushSync();
    };
    return { store, open, close };
  }

  const key = (key: string, init: KeyboardEventInit = {}) =>
    new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...init });

  it("answers nothing to a key held since before the card, or that ends a composition", async () => {
    const { store, open } = openSafeCard();
    const { send, sent } = sender();
    const root = render(Approval, { store, send });
    open();
    const dialog = find(root, "[role=dialog]");
    for (const name of ["Enter", "Escape"]) {
      dialog.dispatchEvent(key(name, { repeat: true }));
      dialog.dispatchEvent(key(name, { isComposing: true }));
    }
    expect(sent).toEqual([]);

    // A new press still runs it.
    dialog.dispatchEvent(key("Enter"));
    await vi.waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0]).toMatchObject({ decision: "allow_once" });
  });

  it("presses no button with a held Enter, and leaves a new press to the button", () => {
    const { store, open } = openSafeCard();
    const root = render(Approval, { store, send: sender().send });
    open();
    const button = find<HTMLButtonElement>(root, "button");
    const held = key("Enter", { repeat: true });
    button.dispatchEvent(held);
    expect(held.defaultPrevented).toBe(true);
    const pressed = key("Enter");
    button.dispatchEvent(pressed);
    expect(pressed.defaultPrevented).toBe(false);
  });

  it("leaves the focus on a filled text field when keepTypingFocus is set, so Enter sends nothing", () => {
    const { store, open, close } = openSafeCard();
    const { send, sent } = sender();
    const onunfocused = vi.fn();
    const input = document.createElement("input");
    input.type = "text";
    input.value = "facture";
    document.body.append(input);
    input.focus();

    const root = render(Approval, { store, send, keepTypingFocus: true, onunfocused });
    open();

    expect(find(root, "[role=dialog]")).not.toBeNull();
    expect(document.activeElement).toBe(input);
    expect(onunfocused).toHaveBeenCalledWith(true);

    input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }));
    expect(sent).toEqual([]);

    close();
    expect(root.querySelector("[role=dialog]")).toBeNull();
    expect(onunfocused).toHaveBeenLastCalledWith(false);
  });

  it("leaves the focus on a filled textarea or a shortcut being recorded when keepTypingFocus is set", () => {
    const area = document.createElement("textarea");
    area.value = "brouillon";
    document.body.append(area);
    area.focus();
    const first = openSafeCard("plan-area");
    render(Approval, { store: first.store, send: sender().send, keepTypingFocus: true });
    first.open();
    expect(document.activeElement).toBe(area);

    const recorder = document.createElement("button");
    recorder.setAttribute("data-recording-shortcut", "");
    document.body.append(recorder);
    recorder.focus();
    const second = openSafeCard("plan-shortcut");
    render(Approval, { store: second.store, send: sender().send, keepTypingFocus: true });
    second.open();
    expect(document.activeElement).toBe(recorder);
  });

  it("takes the focus from an empty text field or a non-text control even with keepTypingFocus", () => {
    const empty = document.createElement("input");
    empty.type = "search";
    empty.value = "";
    document.body.append(empty);
    empty.focus();
    const onunfocused = vi.fn();
    const first = openSafeCard("plan-empty");
    const firstRoot = render(Approval, { store: first.store, send: sender().send, keepTypingFocus: true, onunfocused });
    first.open();
    expect(document.activeElement).toBe(find(firstRoot, "[role=dialog]"));
    expect(onunfocused).not.toHaveBeenCalled();

    const radio = document.createElement("input");
    radio.type = "radio";
    radio.value = "16gb";
    document.body.append(radio);
    radio.focus();
    const second = openSafeCard("plan-radio");
    const secondRoot = render(Approval, { store: second.store, send: sender().send, keepTypingFocus: true });
    second.open();
    expect(document.activeElement).toBe(find(secondRoot, "[role=dialog]"));
  });

  it("still takes the focus from a filled text field by default", () => {
    const input = document.createElement("input");
    input.type = "text";
    input.value = "facture";
    document.body.append(input);
    input.focus();
    const { store, open } = openSafeCard("plan-default");
    const root = render(Approval, { store, send: sender().send });
    open();
    expect(document.activeElement).toBe(find(root, "[role=dialog]"));
  });
});
