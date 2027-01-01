// @vitest-environment happy-dom
// The window that adds a connection, opened from « Fonctions » against a
// fake core: the one field and the known services, the rights before
// anything is added, the sign-in in the browser, and each way it fails.
import { flushSync } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { CatalogueEntry } from "../protocol/CatalogueEntry";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { ConnectionFailure } from "../protocol/ConnectionFailure";
import type { ConnectionInfo } from "../protocol/ConnectionInfo";
import type { ConnectionState } from "../protocol/ConnectionState";
import type { FoundServer } from "../protocol/FoundServer";
import { FULLSCREEN } from "../nav/screen";
import { HudStore } from "../stores/hud.svelte";
import { texts } from "../texts";
import { find, render } from "../ui/test/mount";
import FunctionsSection from "./FunctionsSection.svelte";

const entry = (id: CatalogueEntry["id"], name: string, url: string): CatalogueEntry => ({
  id,
  name: { en: name, fr: name },
  connectionName: name,
  publisher: "Google",
  url,
  reads: ["mail"],
  changes: ["write_drafts"],
  signIn: "client_of_jarvis",
  summary: { en: name, fr: name },
  icon: "M3 6h18v13H3z",
  link: {
    title: { en: "Link it", fr: "Le lier" },
    gives: { en: "It gives access", fr: "Ça donne accès" },
    action: { en: "Link", fr: "Lier" },
  },
});

const AGENDA: CatalogueEntry = {
  ...entry("google_calendar", "Google Agenda", "https://calendarmcp.googleapis.com/mcp/v1"),
  name: { en: "Google Calendar", fr: "Google Agenda" },
  summary: { en: "Your events and availability", fr: "Tes événements et tes disponibilités" },
  example: { en: "What do I have tomorrow?", fr: "Qu'est-ce que j'ai demain ?" },
};
const GMAIL: CatalogueEntry = {
  ...entry("gmail", "Gmail", "https://gmailmcp.googleapis.com/mcp/v1"),
  summary: {
    en: "Your e-mails and drafts. Requires a Gmail mailbox.",
    fr: "Tes mails et tes brouillons. Il faut une boîte Gmail.",
  },
  example: {
    en: "Did I get any important e-mails today?",
    fr: "J'ai reçu des e-mails importants aujourd'hui ?",
  },
};

const info = (id: string, name: string, url: string): ConnectionInfo => ({
  connection: { kind: "online", id, name, url, publisher: null },
  state: { status: "disconnected" },
});

const NOTES = "https://notes.example/mcp";

const METADATA: CommandOutcome = {
  status: "connection_metadata",
  metadata: {
    url: NOTES,
    authorization: { issuer: "https://login.example", scopes: ["notes.read"], registration: "dynamic" },
  },
};

type Answer = CommandOutcome | (() => Promise<CommandOutcome>);
type Answers = Partial<Record<Command["type"], Answer>>;

const BASE: Answers = {
  "plugin.list": { status: "plugins", plugins: [] },
  "connection.list": { status: "connections", connections: [] },
  "connection.catalogue": { status: "connection_catalogue", entries: [AGENDA, GMAIL] },
  "connection.add": { status: "connection", connection: info("c2", "Gmail", GMAIL.url) },
  "connection.connect": { status: "accepted" },
  "connection.disconnect": { status: "accepted" },
  "connection.inspect": METADATA,
};

async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

async function open(answers: Answers = {}) {
  const store = new HudStore({ now: () => 0 });
  const sent: Command[] = [];
  const all = { ...BASE, ...answers };
  const send: Send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    const answer = all[command.type] ?? { status: "rejected", error: { code: "unavailable", command: command.type } };
    return typeof answer === "function" ? answer() : answer;
  });
  const nav = { open: vi.fn() };
  const root = render(FunctionsSection, { hud: store.state, send, nav });
  await settle();
  button(root, texts.connections.add).click();
  await settle();
  const dialog = () => find<HTMLDialogElement>(root, "dialog");
  return { root, sent, store, dialog, nav };
}

function publish(store: HudStore, state: ConnectionState, connectionId = "c2"): void {
  const seq = (store.state.seq ?? 0) + 1;
  store.receive({ seq, tsMs: seq, turnId: null, event: { type: "connection.state", connectionId, state } });
  flushSync();
}

function button(root: ParentNode, label: string): HTMLButtonElement {
  const found = [...root.querySelectorAll("button")].find((one) => one.textContent?.trim() === label);
  if (found === undefined) throw new Error(`no button ${label}`);
  return found;
}

function hasButton(root: ParentNode, label: string): boolean {
  return [...root.querySelectorAll("button")].some((one) => one.textContent?.trim() === label);
}

async function type(dialog: HTMLElement, value: string): Promise<void> {
  const field = find<HTMLInputElement>(dialog, 'input[role="combobox"]');
  field.value = value;
  field.dispatchEvent(new Event("input", { bubbles: true }));
  await settle();
}

async function press(dialog: HTMLElement, key: string): Promise<void> {
  const field = find<HTMLInputElement>(dialog, 'input[role="combobox"]');
  field.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));
  await settle();
}

async function enter(dialog: HTMLElement, value: string): Promise<void> {
  await type(dialog, value);
  await press(dialog, "Enter");
}

const options = (dialog: HTMLElement) =>
  [...dialog.querySelectorAll('[role="option"] .title')].map((name) => name.textContent);

const connectionCommands = (sent: Command[]) =>
  sent
    .map((command) => command.type)
    .filter((type) => ["connection.add", "connection.connect", "connection.disconnect"].includes(type));

/** `service` chosen, added and connected. */
async function ready(service: CatalogueEntry, answers: Answers) {
  const window = await open({
    "connection.add": { status: "connection", connection: info("c2", service.connectionName, service.url) },
    ...answers,
  });
  await enter(window.dialog(), service.connectionName);
  button(window.dialog(), texts.connections.connect).click();
  await settle();
  publish(window.store, { status: "connected", tools: [] });
  return window;
}

/** Gmail chosen, added, its sign-in page open. */
async function signingIn(answers: Answers = {}) {
  const window = await open(answers);
  await enter(window.dialog(), "gmail");
  button(window.dialog(), texts.connections.connect).click();
  await settle();
  publish(window.store, { status: "authorizing" });
  return window;
}

describe("the window that adds a connection", () => {
  beforeEach(() => {
    vi.spyOn(HTMLDialogElement.prototype, "showModal").mockImplementation(function (this: HTMLDialogElement) {
      this.setAttribute("open", "");
    });
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("filters the known services and chooses one with the arrows and Enter", async () => {
    const { dialog } = await open();
    expect(options(dialog())).toEqual(["Google Agenda", "Gmail", "Playwright", "Git"]);
    await type(dialog(), "gmail");
    expect(options(dialog())).toEqual(["Gmail"]);

    await type(dialog(), "");
    await press(dialog(), "ArrowDown");
    const field = find<HTMLInputElement>(dialog(), 'input[role="combobox"]');
    const active = field.getAttribute("aria-activedescendant") ?? "";
    expect(active).toMatch(/-gmail$/);
    expect(dialog().querySelector('[aria-selected="true"]')?.id).toBe(active);
    await press(dialog(), "ArrowUp");
    await press(dialog(), "Enter");
    expect(dialog().textContent).toContain(texts.connections.dialog.knownBy("Google"));
  });

  it("shows a test service from what its catalogue entry carries", async () => {
    const custom: CatalogueEntry = {
      ...entry("service_de_test", "Service de test", "https://test.example/mcp"),
      name: { en: "Test service", fr: "Service de test" },
      summary: { en: "Un service de test", fr: "Un service de test" },
      icon: "M1 2h3v4H1z",
    };
    const { dialog } = await open({
      "connection.catalogue": { status: "connection_catalogue", entries: [custom] },
    });
    const option = [...dialog().querySelectorAll('[role="option"]')].find(
      (one) => one.querySelector(".title")?.textContent === "Service de test",
    );
    expect(option?.querySelector(".help")?.textContent).toBe("Un service de test");
    expect(option?.querySelector("svg path")?.getAttribute("d")).toBe("M1 2h3v4H1z");
  });

  it("tells under Gmail that a Gmail mailbox is required, before linking", async () => {
    const { dialog } = await open();
    const gmail = [...dialog().querySelectorAll('[role="option"]')].find(
      (option) => option.querySelector(".title")?.textContent === "Gmail",
    );
    expect(gmail?.querySelector(".help")?.textContent).toBe(
      "Tes mails et tes brouillons. Il faut une boîte Gmail.",
    );
    expect(gmail?.querySelector(".help")?.textContent).toContain("Il faut une boîte Gmail.");
  });

  it("scrolls the list to the choice the arrows reach", async () => {
    const scrolled = vi.spyOn(HTMLElement.prototype, "scrollIntoView");
    const { dialog } = await open();
    await press(dialog(), "ArrowUp");
    expect(scrolled.mock.contexts.at(-1)).toBe(dialog().querySelector('[aria-selected="true"]'));
  });

  it.each(["Microsoft", "web", "Node"])("searches for « %s », which no program is named", async (word) => {
    const { dialog, sent } = await open();
    await enter(dialog(), word);
    expect(sent).toContainEqual({ type: "connection.search", service: word });
  });

  it("shows the rights before anything is added, then adds, connects and follows", async () => {
    const { root, dialog, sent, store } = await open();
    await enter(dialog(), "gmail");
    expect(dialog().textContent).toContain("Jarvis pourra lire");
    expect(dialog().textContent).toContain("tes mails");
    expect(dialog().textContent).toContain("écrire un brouillon");
    expect(connectionCommands(sent)).toEqual([]);

    button(dialog(), "Se connecter").click();
    await settle();
    expect(sent.slice(-2)).toEqual([
      { type: "connection.add", name: "Gmail", url: GMAIL.url, publisher: "Google" },
      { type: "connection.connect", connectionId: "c2" },
    ]);
    publish(store, { status: "authorizing" });
    expect(dialog().textContent).toContain(texts.connections.authorizingHint);
    expect(dialog().textContent).toContain(texts.connections.dialog.pageOpened("Google"));
    publish(store, { status: "connected", tools: [{ name: "a", description: "A.", effect: { changes: true, reversible: true, leaves: true, ask: "default" } }] });
    expect(dialog().querySelector('[role="status"]')?.textContent).toBe("C'est prêt");
    expect(dialog().textContent).toContain("Les autorisations se règlent dans Fonctions.");
    button(dialog(), "Terminer").click();
    flushSync();
    expect(root.querySelector("dialog")).toBeNull();
  });

  it("keeps the title and the actions out of what a step scrolls past", async () => {
    const { dialog } = await open();
    await enter(dialog(), "gmail");
    const foot = find<HTMLElement>(dialog(), ".content > .foot:last-child");
    expect([...foot.querySelectorAll("button")].map((one) => one.textContent?.trim())).toEqual(["Se connecter", "Retour"]);
    expect(dialog().querySelector(".content h2")).toBeNull();
  });

  it("starts each step at its top, whatever the last one had scrolled", async () => {
    const { dialog } = await open();
    const content = find<HTMLElement>(dialog(), ".content");
    // jsdom lays nothing out: the offset is held by hand.
    Object.defineProperty(content, "scrollTop", { value: 120, writable: true });
    await enter(dialog(), "gmail");
    expect(content.scrollTop).toBe(0);
  });

  it("focuses the main button of a step without scrolling past its header", async () => {
    const { dialog } = await open();
    const focus = vi.spyOn(HTMLElement.prototype, "focus");
    await enter(dialog(), "gmail");
    const main = find<HTMLElement>(dialog(), ".foot button.primary");
    expect(focus.mock.calls[focus.mock.contexts.indexOf(main)]).toEqual([{ preventScroll: true }]);
  });

  it("reads a pasted address: sign-in service, rights asked, a name to change, no publisher", async () => {
    const { dialog, sent } = await open();
    await enter(dialog(), NOTES);
    expect(sent.at(-1)).toEqual({ type: "connection.inspect", url: NOTES });
    expect(dialog().textContent).toContain("login.example");
    expect(dialog().textContent).toContain("Droits demandés");
    expect(dialog().textContent).toContain("notes.read");
    const name = find<HTMLInputElement>(dialog(), "input");
    expect(name.value).toBe("notes.example");
    name.value = "Notes";
    name.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    button(dialog(), "Se connecter").click();
    await settle();
    expect(sent).toContainEqual({ type: "connection.add", name: "Notes", url: NOTES, publisher: null });
  });

  it("leaves out « Droits demandés » when the server gives none", async () => {
    const { dialog } = await open({
      "connection.inspect": { status: "connection_metadata", metadata: { url: NOTES, authorization: null } },
    });
    await enter(dialog(), NOTES);
    expect(dialog().textContent).toContain(texts.connections.dialog.noSignIn);
    expect(dialog().textContent).toContain(texts.connections.dialog.opensWithoutAccount);
    expect(dialog().textContent).not.toContain("Droits demandés");
  });

  it("still takes an address when the catalogue is refused", async () => {
    const { dialog, sent } = await open({
      "connection.catalogue": { status: "rejected", error: { code: "unavailable", command: "connection.catalogue" } },
    });
    expect(options(dialog())).toEqual(["Playwright", "Git"]);
    await enter(dialog(), NOTES);
    expect(sent.at(-1)).toEqual({ type: "connection.inspect", url: NOTES });
    expect(hasButton(dialog(), "Se connecter")).toBe(true);
  });

  it("says an address that is not whole, and searches nothing for it", async () => {
    const { dialog, sent } = await open();
    await enter(dialog(), "notes.example");
    expect(find(dialog(), "[role=alert]").textContent).toContain(texts.connections.dialog.badUrl);
    expect(sent.some((command) => ["connection.inspect", "connection.search"].includes(command.type))).toBe(false);
  });

  const MCP = "https://mcp.notion.com/mcp";
  const server = (url: string, publisher: string, official: boolean): FoundServer => ({
    url,
    publisher,
    origin: "registry",
    official,
  });
  const found = (...servers: FoundServer[]): CommandOutcome => ({
    status: "connection_search",
    search: { result: "found", servers },
  });
  const inspected = (url: string): CommandOutcome => ({
    status: "connection_metadata",
    metadata: { url, authorization: { issuer: "https://login.example", scopes: [], registration: "dynamic" } },
  });
  const searching = (answers: Answers) => open({ "connection.inspect": inspected(MCP), ...answers });
  const readings = (sent: Command[]) => sent.filter((command) => command.type === "connection.inspect");

  it("searches a name it does not hold, shows the official server, then adds it under that name", async () => {
    const { dialog, sent } = await searching({ "connection.search": found(server(MCP, "notion.com", true)) });
    await type(dialog(), "Notion");
    expect(dialog().textContent).toContain(texts.connections.dialog.enterName("Notion"));
    await press(dialog(), "Enter");
    await settle();
    expect(sent).toContainEqual({ type: "connection.search", service: "Notion" });
    expect(dialog().textContent).toContain(texts.connections.dialog.official);
    expect(dialog().textContent).toContain(MCP);
    expect(dialog().textContent).toContain(texts.connections.dialog.origins.registry);
    expect(dialog().querySelector("[role=alert]")).toBeNull();

    button(dialog(), "Continuer").click();
    await settle();
    expect(connectionCommands(sent)).toEqual([]);
    button(dialog(), "Se connecter").click();
    await settle();
    expect(sent).toContainEqual({ type: "connection.add", name: "Notion", url: MCP, publisher: "notion.com" });
  });

  it("warns of a server that is not the service's, which Enter does not pass", async () => {
    const { dialog } = await searching({ "connection.search": found(server(MCP, "carnet.example", false)) });
    await enter(dialog(), "Carnet Plus");
    await settle();
    expect(find(dialog(), "[role=alert]").textContent).toContain(texts.connections.dialog.unofficialAdvice);
    await press(dialog(), "Enter");
    expect(hasButton(dialog(), "Se connecter")).toBe(false);
    button(dialog(), "Continuer quand même").click();
    await settle();
    expect(hasButton(dialog(), "Se connecter")).toBe(true);
  });

  it("names who signs in to another server than the service's, never the service", async () => {
    const { dialog, store } = await searching({ "connection.search": found(server(MCP, "carnet.example", false)) });
    await enter(dialog(), "Notion");
    await settle();
    expect(dialog().textContent).toContain("login.example");
    expect(dialog().textContent).not.toContain(texts.connections.dialog.yourAccount("Notion"));
    button(dialog(), "Continuer quand même").click();
    await settle();
    button(dialog(), "Se connecter").click();
    await settle();
    publish(store, { status: "authorizing" });
    expect(dialog().textContent).toContain(texts.connections.dialog.pageOpened("carnet.example"));
  });

  it("lets one of several servers be chosen with the arrows and Enter", async () => {
    const second = "https://mcp.carnet.example/mcp";
    const { dialog, sent } = await searching({
      "connection.search": found(server(MCP, "one.example", false), server(second, "carnet.example", false)),
      "connection.inspect": inspected(second),
    });
    await enter(dialog(), "Carnet");
    await settle();
    expect(options(dialog())).toEqual(["one.example", "carnet.example"]);
    expect(readings(sent)).toEqual([]);
    await press(dialog(), "ArrowDown");
    await press(dialog(), "Enter");
    await settle();
    expect(readings(sent)).toEqual([{ type: "connection.inspect", url: second }]);
    expect(dialog().textContent).toContain(second);
  });

  it.each<[string, CommandOutcome, string, string]>([
    [
      "nothing is found",
      { status: "connection_search", search: { result: "not_found" } },
      texts.connections.dialog.nothing("Zorglub"),
      texts.connections.dialog.searchAgain,
    ],
    [
      "the registry cannot be read",
      { status: "connection_search", search: { result: "registry_unreachable" } },
      "Jarvis n'a pas pu joindre ce service",
      texts.connections.retry,
    ],
  ])("says when %s, gives no address, and searches again", async (_case, answer, title, again) => {
    const { dialog, sent } = await searching({ "connection.search": answer });
    await enter(dialog(), "Zorglub");
    await settle();
    expect(find(dialog(), "[role=alert]").textContent).toContain(title);
    expect(dialog().textContent).not.toContain("https://");
    button(dialog(), again).click();
    await settle();
    expect(sent.filter((command) => command.type === "connection.search")).toHaveLength(2);
  });

  it.each(["Arrêter", "Escape"])("stops the search with %s, and shows nothing of a late answer", async (way) => {
    let answer = (_: CommandOutcome) => {};
    const { root, dialog, sent } = await searching({
      "connection.search": () => new Promise<CommandOutcome>((resolve) => (answer = resolve)),
      "connection.search_cancel": { status: "accepted" },
    });
    await enter(dialog(), "Notion");
    expect(dialog().textContent).toContain(texts.connections.dialog.searching("Notion"));
    if (way === "Escape") dialog().dispatchEvent(new Event("cancel", { cancelable: true }));
    else button(dialog(), way).click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "connection.search_cancel" });
    answer(found(server(MCP, "notion.com", true)));
    await settle();
    expect(readings(sent)).toEqual([]);
    if (way === "Escape") expect(root.querySelector("dialog")).toBeNull();
    else expect(options(dialog())).toHaveLength(4);
  });

  it("keeps waiting on the first search cancel across repeated edits before searching again", async () => {
    let finishCancel = () => {};
    let cancels = 0;
    const { dialog, sent } = await searching({
      "connection.search": () => new Promise<CommandOutcome>(() => {}),
      "connection.search_cancel": () => {
        cancels += 1;
        if (cancels === 1) return new Promise<CommandOutcome>((resolve) => (finishCancel = () => resolve({ status: "accepted" })));
        return Promise.resolve({ status: "accepted" });
      },
    });
    await enter(dialog(), "Notion");
    await enter(dialog(), "Linear");
    await enter(dialog(), "Figma");
    expect(cancels).toBe(1);
    expect(sent.filter((command) => command.type === "connection.search")).toEqual([
      { type: "connection.search", service: "Notion" },
    ]);
    finishCancel();
    await settle();
    expect(sent.filter((command) => command.type === "connection.search")).toEqual([
      { type: "connection.search", service: "Notion" },
      { type: "connection.search", service: "Figma" },
    ]);
  });

  it("sends no search cancel when stopping while inspecting a server chosen from the list", async () => {
    const second = "https://mcp.carnet.example/mcp";
    const { dialog, sent } = await searching({
      "connection.search": found(server(MCP, "one.example", false), server(second, "carnet.example", false)),
      "connection.inspect": () => new Promise<CommandOutcome>(() => {}),
      "connection.search_cancel": { status: "accepted" },
    });
    await enter(dialog(), "Carnet");
    await settle();
    await press(dialog(), "Enter");
    button(dialog(), "Arrêter").click();
    await settle();
    expect(sent.some((command) => command.type === "connection.search_cancel")).toBe(false);
  });

  it.each(["Notion\tMCP", "a".repeat(81)])(
    "answers not found without searching when the typed name cannot be a connection text",
    async (bad) => {
      const { dialog, sent } = await searching({ "connection.search": found(server(MCP, "notion.com", true)) });
      await enter(dialog(), bad);
      await settle();
      expect(find(dialog(), "[role=alert]").textContent).toContain(texts.connections.dialog.nothing(bad));
      expect(hasButton(dialog(), texts.connections.dialog.searchAgain)).toBe(false);
      expect(sent.some((command) => command.type === "connection.search")).toBe(false);
    },
  );

  it("omits an empty publisher on add and names the server host while waiting", async () => {
    const { dialog, sent, store } = await searching({
      "connection.search": found(server(MCP, "", false)),
      "connection.add": { status: "connection", connection: info("c2", "Notion", MCP) },
    });
    await enter(dialog(), "Notion");
    await settle();
    button(dialog(), "Continuer quand même").click();
    await settle();
    button(dialog(), "Se connecter").click();
    await settle();
    expect(sent).toContainEqual({ type: "connection.add", name: "Notion", url: MCP, publisher: null });
    publish(store, { status: "authorizing" });
    expect(dialog().textContent).toContain(texts.connections.dialog.pageOpened("mcp.notion.com"));
    expect(dialog().textContent).not.toContain(texts.connections.dialog.pageOpened("Notion"));
  });

  it.each<[ConnectionFailure, string, string]>([
    ["not_mcp", "Lire à nouveau", texts.connections.adviceBeforeAdding.not_mcp],
    ["unreachable", "Réessayer", texts.connections.adviceBeforeAdding.unreachable],
  ])("says what to do when the address cannot be read: %s", async (failure, again, advice) => {
    const { dialog, sent } = await open({
      "connection.inspect": { status: "rejected", error: { code: "connection_failed", failure } },
    });
    await enter(dialog(), NOTES);
    expect(find(dialog(), "[role=alert]").textContent).toContain(advice);
    button(dialog(), again).click();
    await settle();
    expect(sent.filter((command) => command.type === "connection.inspect")).toHaveLength(2);
  });

  it("drops the answer of a read that was stopped", async () => {
    let answer = (_: CommandOutcome) => {};
    const { dialog } = await open({
      "connection.inspect": () => new Promise<CommandOutcome>((resolve) => (answer = resolve)),
    });
    await enter(dialog(), NOTES);
    button(dialog(), "Arrêter").click();
    answer(METADATA);
    await settle();
    expect(hasButton(dialog(), "Se connecter")).toBe(false);
    expect(options(dialog())).toHaveLength(4);
  });

  it("stops at a server Jarvis cannot register with, nothing added", async () => {
    const { dialog, sent } = await open({
      "connection.inspect": {
        status: "connection_metadata",
        metadata: { url: NOTES, authorization: { issuer: null, scopes: [], registration: "unsupported" } },
      },
    });
    await enter(dialog(), NOTES);
    expect(find(dialog(), "[role=alert]").textContent).toContain(texts.connections.adviceBeforeAdding.authorization_unsupported);
    expect(hasButton(dialog(), "Se connecter")).toBe(false);
    expect(hasButton(dialog(), "Choisir un autre service")).toBe(true);
    expect(connectionCommands(sent)).toEqual([]);
  });

  it("leads to the page of a service already added, seen by its address", async () => {
    const { root, dialog, sent } = await open({
      "connection.list": { status: "connections", connections: [info("c1", "Mon courrier", GMAIL.url)] },
    });
    expect(dialog().querySelector('[role="option"][id$="-gmail"]')?.textContent).toContain("Déjà ajouté");
    await enter(dialog(), GMAIL.url);
    expect(dialog().textContent).toContain("Mon courrier");
    expect(sent.some((command) => command.type === "connection.inspect")).toBe(false);
    button(dialog(), "Voir sa page").click();
    flushSync();
    expect(root.querySelector("dialog")).toBeNull();
    expect(find(root, ".card").getAttribute("aria-label")).toBe("Mon courrier");
  });

  it("shows the same screen when the core says the address is already added", async () => {
    let listed: ConnectionInfo[] = [];
    const { root, dialog } = await open({
      "connection.list": () => Promise.resolve({ status: "connections", connections: listed }),
      "connection.add": { status: "rejected", error: { code: "connection_exists", connectionId: "c9" } },
    });
    await enter(dialog(), "gmail");
    listed = [info("c9", "Gmail de Jarvis", GMAIL.url)];
    button(dialog(), "Se connecter").click();
    await settle();
    expect(dialog().textContent).toContain(texts.connections.dialog.added);
    expect(dialog().textContent).toContain("Gmail de Jarvis");
    button(dialog(), "Voir sa page").click();
    await settle();
    expect(find(root, ".card").getAttribute("aria-label")).toBe("Gmail de Jarvis");
  });

  it.each<[ConnectionFailure, string]>([
    ["authorization_refused", "Connexion refusée"],
    ["authorization_timed_out", "La connexion a expiré"],
  ])("tries again without adding twice after %s", async (failure, title) => {
    const { dialog, sent, store } = await signingIn();
    publish(store, { status: "failed", failure });
    const alert = find(dialog(), "[role=alert]").textContent;
    expect(alert).toContain(title);
    expect(alert).toContain(texts.connections.advice[failure]);

    button(dialog(), "Réessayer").click();
    await settle();
    expect(dialog().querySelector("[role=alert]")).toBeNull();
    expect(connectionCommands(sent)).toEqual(["connection.add", "connection.connect", "connection.connect"]);
  });

  it("offers another service when this one does not take Jarvis", async () => {
    const { dialog, store } = await signingIn();
    publish(store, { status: "failed", failure: "authorization_unsupported" });
    expect(hasButton(dialog(), "Réessayer")).toBe(false);
    button(dialog(), "Choisir un autre service").click();
    await settle();
    expect(options(dialog())).toHaveLength(4);
  });

  it("opens the page again with no failure in between", async () => {
    const { dialog, sent, store } = await signingIn();
    button(dialog(), "Rouvrir la page").click();
    publish(store, { status: "disconnected" });
    expect(dialog().querySelector("[role=alert]")).toBeNull();
    await settle();
    publish(store, { status: "authorizing" });
    expect(connectionCommands(sent)).toEqual([
      "connection.add",
      "connection.connect",
      "connection.disconnect",
      "connection.connect",
    ]);
    expect(dialog().querySelector("[role=alert]")).toBeNull();
    expect(hasButton(dialog(), "Rouvrir la page")).toBe(true);
  });

  it.each(["Annuler", "Escape"])("really stops the wait with %s", async (way) => {
    const { root, dialog, sent } = await signingIn();
    if (way === "Escape") dialog().dispatchEvent(new Event("cancel", { cancelable: true }));
    else button(dialog(), way).click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "connection.disconnect", connectionId: "c2" });
    expect(root.querySelector("dialog")).toBeNull();
  });

  it("adds nothing on an Enter held down from the screen before", async () => {
    const { dialog, sent } = await open();
    await enter(dialog(), NOTES);
    const name = find<HTMLInputElement>(dialog(), "input");
    name.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", repeat: true, bubbles: true, cancelable: true }));
    await settle();
    expect(connectionCommands(sent)).toEqual([]);
  });

  it("speaks of no added connection when reading the address fails on sign-in", async () => {
    const refused = (failure: ConnectionFailure): Answers => ({
      "connection.inspect": { status: "rejected", error: { code: "connection_failed", failure } },
    });
    const first = await open(refused("authorization_unsupported"));
    await enter(first.dialog(), NOTES);
    expect(find(first.dialog(), "[role=alert]").textContent).toContain(texts.connections.adviceBeforeAdding.authorization_unsupported);
    expect(hasButton(first.dialog(), "Réessayer")).toBe(false);

    const second = await open(refused("authorization_refused"));
    await enter(second.dialog(), NOTES);
    expect(find(second.dialog(), "[role=alert]").textContent).toContain(texts.connections.adviceBeforeAdding.authorization_refused);
  });

  it("cannot be left while the connection is being added", async () => {
    const { root, dialog } = await open({ "connection.add": () => new Promise<CommandOutcome>(() => {}) });
    await enter(dialog(), "gmail");
    button(dialog(), "Se connecter").click();
    await settle();
    button(dialog(), "Retour").click();
    dialog().dispatchEvent(new Event("cancel", { cancelable: true }));
    await settle();
    expect(root.querySelector("dialog")).not.toBeNull();
    expect(hasButton(dialog(), "Retour")).toBe(true);
  });

  it("opens the page of an added service on Enter, with an empty field", async () => {
    const { root, dialog } = await open({
      "connection.list": { status: "connections", connections: [info("c1", "Mon courrier", GMAIL.url)] },
    });
    await press(dialog(), "ArrowDown");
    await press(dialog(), "Enter");
    await press(dialog(), "Enter");
    expect(root.querySelector("dialog")).toBeNull();
    expect(find(root, ".card").getAttribute("aria-label")).toBe("Mon courrier");
  });

  it("closes from its first screen with « Fermer »", async () => {
    const { root, dialog } = await open();
    button(dialog(), "Fermer").click();
    flushSync();
    expect(root.querySelector("dialog")).toBeNull();
  });

  it("closes from its cross", async () => {
    const { root, dialog } = await open();
    find<HTMLButtonElement>(dialog(), "button.close").click();
    flushSync();
    expect(root.querySelector("dialog")).toBeNull();
  });

  it("leaves the focus on an approval card when its screen changes", async () => {
    const { dialog, store } = await signingIn();
    const card = document.createElement("button");
    card.setAttribute("data-approval-card", "");
    document.body.append(card);
    card.focus();
    publish(store, { status: "connected", tools: [] });
    await settle();
    expect(dialog().textContent).toContain(texts.connections.dialog.eyebrow);
    expect(document.activeElement).toBe(card);
    card.remove();
  });

  it("opens again when the browser closes it while the connection is being added", async () => {
    const { dialog } = await open({ "connection.add": () => new Promise<CommandOutcome>(() => {}) });
    await enter(dialog(), "gmail");
    button(dialog(), "Se connecter").click();
    await settle();
    const cross = find<HTMLButtonElement>(dialog(), "button.close");
    expect(cross.getAttribute("aria-disabled")).toBe("true");
    cross.click();
    flushSync();
    dialog().removeAttribute("open");
    dialog().dispatchEvent(new Event("close"));
    expect(dialog().hasAttribute("open")).toBe(true);
  });

  it("cancels again, and connects nothing, when « Annuler » was refused", async () => {
    let refused = true;
    const { root, dialog, sent } = await signingIn({
      "connection.disconnect": () =>
        Promise.resolve<CommandOutcome>(
          refused
            ? { status: "rejected", error: { code: "unavailable", command: "connection.disconnect" } }
            : { status: "accepted" },
        ),
    });
    button(dialog(), "Annuler").click();
    await settle();
    refused = false;
    button(dialog(), "Réessayer").click();
    await settle();
    expect(connectionCommands(sent)).toEqual([
      "connection.add",
      "connection.connect",
      "connection.disconnect",
      "connection.disconnect",
    ]);
    expect(root.querySelector("dialog")).toBeNull();
  });

  it("leaves no button under a second Enter while waiting", async () => {
    const { dialog } = await signingIn();
    await settle();
    expect(document.activeElement).toBe(find(dialog(), "h2"));
  });

  it("signs out again before connecting when « Rouvrir la page » was refused", async () => {
    let refused = true;
    const { dialog, sent } = await signingIn({
      "connection.disconnect": () =>
        Promise.resolve<CommandOutcome>(
          refused
            ? { status: "rejected", error: { code: "unavailable", command: "connection.disconnect" } }
            : { status: "accepted" },
        ),
    });
    button(dialog(), "Rouvrir la page").click();
    await settle();
    refused = false;
    button(dialog(), "Réessayer").click();
    await settle();
    expect(connectionCommands(sent)).toEqual([
      "connection.add",
      "connection.connect",
      "connection.disconnect",
      "connection.disconnect",
      "connection.connect",
    ]);
  });

  it.each(["the field", "body"])("keeps Escape from the page and closes, from %s", async (from) => {
    const { root, dialog } = await open();
    const page = vi.fn();
    window.addEventListener("keydown", page);
    const escape = new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
    const target = from === "body" ? document.body : find(dialog(), 'input[role="combobox"]');
    target.dispatchEvent(escape);
    window.removeEventListener("keydown", page);
    expect(page).not.toHaveBeenCalled();
    expect(escape.defaultPrevented).toBe(true);
    flushSync();
    expect(root.querySelector("dialog")).toBeNull();
  });

  it("keeps the focus on a button while the page opens again", async () => {
    const { dialog } = await signingIn();
    button(dialog(), "Rouvrir la page").focus();
    button(dialog(), "Rouvrir la page").click();
    flushSync();
    expect(document.activeElement).toBe(button(dialog(), "Annuler"));
  });

  it.each([
    [AGENDA, "Qu'est-ce que j'ai demain ?"],
    [GMAIL, "J'ai reçu des e-mails importants aujourd'hui ?"],
  ])("offers the example of $connectionName once connected, and sends it with « Essayer »", async (service, example) => {
    const window = await ready(service, { "turn.submit": { status: "accepted" } });
    expect(window.dialog().textContent).toContain(`« ${example} »`);
    const described = button(window.dialog(), "Essayer").getAttribute("aria-describedby") ?? "";
    const description = described.split(" ").map((id) => window.dialog().querySelector(`[id="${id}"]`)?.textContent);
    expect(description.join(" ")).toContain("C'est prêt");
    expect(description.join(" ")).toContain(example);

    button(window.dialog(), "Essayer").click();
    await settle();
    expect(window.sent.at(-1)).toEqual({ type: "turn.submit", text: example, attachments: null });
    expect(window.nav.open).toHaveBeenCalledExactlyOnceWith(FULLSCREEN);
    expect(window.root.querySelector("dialog")).toBeNull();
  });

  it("stays open and says why when Jarvis refuses the example", async () => {
    const window = await ready(GMAIL, {
      "turn.submit": { status: "rejected", error: { code: "model_unavailable" } },
    });
    button(window.dialog(), "Essayer").click();
    await settle();
    expect(window.dialog().querySelector('[role="alert"]')?.textContent).toContain(texts.entry.modelUnavailable);
    expect(window.nav.open).not.toHaveBeenCalled();
    expect(button(window.dialog(), "Essayer").getAttribute("aria-disabled")).toBe("false");
  });

  it("drops the example's refusal once the connection is made again", async () => {
    const window = await ready(GMAIL, {
      "turn.submit": { status: "rejected", error: { code: "model_unavailable" } },
    });
    button(window.dialog(), "Essayer").click();
    await settle();
    publish(window.store, { status: "failed", failure: "lost" });
    button(window.dialog(), texts.connections.retry).click();
    await settle();
    publish(window.store, { status: "connected", tools: [] });
    expect(window.dialog().querySelector('[role="alert"]')).toBeNull();
  });

  it("sends the example once, and leaves the user be when closed before the answer", async () => {
    let answer: (outcome: CommandOutcome) => void = () => {};
    const window = await ready(GMAIL, { "turn.submit": () => new Promise((resolve) => (answer = resolve)) });
    button(window.dialog(), "Essayer").click();
    button(window.dialog(), "Essayer").click();
    await settle();
    expect(window.sent.filter((command) => command.type === "turn.submit")).toHaveLength(1);
    button(window.dialog(), "Terminer").click();
    answer({ status: "accepted" });
    await settle();
    expect(window.nav.open).not.toHaveBeenCalled();
  });

  it("only offers to finish for an address the catalogue does not hold", async () => {
    const { dialog, store } = await open({
      "connection.add": { status: "connection", connection: info("c2", "notes.example", NOTES) },
    });
    await enter(dialog(), NOTES);
    button(dialog(), "Se connecter").click();
    await settle();
    publish(store, { status: "connected", tools: [] });
    expect(dialog().textContent).toContain(texts.connections.dialog.askAnything("notes.example"));
    expect(hasButton(dialog(), "Essayer")).toBe(false);
    const described = button(dialog(), "Terminer").getAttribute("aria-describedby") ?? "";
    const description = described.split(" ").map((id) => dialog().querySelector(`[id="${id}"]`)?.textContent);
    expect(description.join(" ")).toContain("C'est prêt");
    expect(description.join(" ")).toContain(texts.connections.dialog.askAnything("notes.example"));
  });
});
