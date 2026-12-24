// @vitest-environment happy-dom
// The connections in « Fonctions », against a fake core: listed beside the
// plugins as « Connexion », each state of their page, connect, reconnect,
// disconnect and remove, their tools set as a plugin's, and the window
// that reads a server's address, adds it and follows its sign-in.
import { flushSync } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { CatalogueEntry } from "../protocol/CatalogueEntry";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { ConnectionInfo } from "../protocol/ConnectionInfo";
import type { ConnectionState } from "../protocol/ConnectionState";
import type { PluginInfo } from "../protocol/PluginInfo";
import { HudStore } from "../stores/hud.svelte";
import { texts } from "../texts";
import { find, render } from "../ui/test/mount";
import FunctionsSection from "./FunctionsSection.svelte";

const WEB: PluginInfo = {
  manifest: {
    plugin: {
      id: "jarvis.websearch",
      name: "Recherche web",
      description: "Cherche sur le web.",
      version: "0.1.0",
      api: "1",
      defaultEnabled: true,
      permissions: [],
      hosts: [],
      requires: [],
    },
    engine: { mcp: [], skills: null, hooks: [], tools: [] },
    front: null,
    interface: null,
    settings: [],
  },
  state: { status: "running" },
};

const AGENDA: ConnectionInfo = {
  connection: { id: "c1", name: "Agenda", url: "https://agenda.example/mcp", publisher: "Exemple" },
  state: { status: "disconnected" },
};

const CONNECTED: ConnectionState = {
  status: "connected",
  tools: [{ name: "events.create", description: "Crée un événement.", confirm: "online_service" }],
};

const PERMISSIONS: CommandOutcome = {
  status: "permission_settings",
  settings: { revision: 2, rules: [], protectedFolders: [], forbiddenFolders: [], folderDeletion: false },
  dataFolder: "C:\\data",
};

type Answers = Partial<Record<Command["type"], CommandOutcome>>;

function core(answers: Answers): { send: Send; sent: Command[] } {
  const sent: Command[] = [];
  const send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    return answers[command.type] ?? { status: "rejected", error: { code: "unavailable", command: command.type } };
  });
  return { send, sent };
}

async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

const BASE: Answers = {
  "plugin.list": { status: "plugins", plugins: [WEB] },
  "connection.list": { status: "connections", connections: [AGENDA] },
  "permission.settings": PERMISSIONS,
};

function mount(answers: Answers = {}): { root: HTMLElement; sent: Command[]; store: HudStore } {
  const store = new HudStore({ now: () => 0 });
  const { send, sent } = core({ ...BASE, ...answers });
  const root = render(FunctionsSection, { hud: store.state, send });
  return { root, sent, store };
}

function publish(store: HudStore, state: ConnectionState | null, connectionId = "c1"): void {
  const seq = (store.state.seq ?? 0) + 1;
  const event =
    state === null
      ? { type: "connection.removed" as const, connectionId }
      : { type: "connection.state" as const, connectionId, state };
  store.receive({ seq, tsMs: seq, turnId: null, event });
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

async function openAgenda(answers: Answers = {}): Promise<ReturnType<typeof mount>> {
  const mounted = mount(answers);
  await settle();
  const row = [...mounted.root.querySelectorAll<HTMLButtonElement>("button.row")].find((one) =>
    one.textContent?.includes("Agenda"),
  );
  row?.click();
  flushSync();
  return mounted;
}

function type(input: HTMLInputElement, value: string): void {
  input.value = value;
  input.dispatchEvent(new Event("input", { bubbles: true }));
  flushSync();
}

const GMAIL: CatalogueEntry = {
  id: "gmail",
  name: "Gmail",
  publisher: "Google",
  url: "https://gmailmcp.googleapis.com/mcp/v1",
  reads: ["mail"],
  changes: ["write_drafts"],
  signIn: "client_of_jarvis",
};

describe("connections in « Fonctions »", () => {
  beforeEach(() => {
    vi.spyOn(HTMLDialogElement.prototype, "showModal").mockImplementation(function (this: HTMLDialogElement) {
      this.setAttribute("open", "");
    });
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("links a known service in one click, without an address or a key", async () => {
    const connection = { id: "c2", name: "Gmail", url: GMAIL.url, publisher: "Google" };
    const { root, sent, store } = mount({
      "connection.catalogue": { status: "connection_catalogue", entries: [GMAIL] },
      "connection.add": { status: "connection", connection: { connection, state: { status: "disconnected" } } },
      "connection.connect": { status: "accepted" },
    });
    await settle();
    button(root, texts.connections.add).click();
    flushSync();
    await settle();
    const dialog = find<HTMLDialogElement>(root, "dialog");
    expect(dialog.textContent).toContain("Lit : tes mails.");
    expect(dialog.textContent).toContain("écrire un brouillon");

    find<HTMLButtonElement>(dialog, 'button[aria-label="Lier Gmail"]').click();
    await settle();
    expect(sent).toContainEqual({ type: "connection.add", name: "Gmail", url: GMAIL.url, publisher: "Google" });
    expect(sent.at(-1)).toEqual({ type: "connection.connect", connectionId: "c2" });
    publish(store, { status: "authorizing" }, "c2");
    expect(dialog.textContent).toContain(texts.connections.authorizingHint);
  });

  it("lists a connection after the plugins, as « Connexion », counted on once connected", async () => {
    const { root, store } = mount();
    await settle();
    const rows = [...root.querySelectorAll(".row")];
    expect(rows.map((row) => row.querySelector(".name")?.textContent)).toEqual(["Recherche web", "Agenda"]);
    expect(rows[1].textContent).toContain("Connexion · Déconnectée");
    expect(root.textContent).toContain("1 activée sur 2");

    publish(store, CONNECTED);
    expect(root.textContent).toContain("2 activées sur 2");
    expect(root.querySelectorAll(".row")[1].textContent).toContain("Connexion · 1 outil · Connectée");
  });

  it("shows a disconnected connection's page and connects it", async () => {
    const { root, sent, store } = await openAgenda({ "connection.connect": { status: "accepted" } });
    expect(find(root, ".card h3").textContent).toBe("Agenda");
    expect(root.textContent).toContain("Par Exemple");
    expect(root.textContent).toContain("https://agenda.example/mcp");
    expect(root.textContent).toContain(texts.connections.toolsLater);

    button(root, "Se connecter").click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "connection.connect", connectionId: "c1" });

    publish(store, { status: "authorizing" });
    expect(root.textContent).toContain(texts.connections.authorizingHint);
    expect(hasButton(root, "Annuler")).toBe(true);
    expect(hasButton(root, "Se connecter")).toBe(false);
  });

  it("offers to try again after a refused or expired sign-in", async () => {
    const { root, store } = await openAgenda();
    publish(store, { status: "failed", failure: "authorization_refused" });
    expect(find(root, ".card .meta .problem").textContent).toBe("Connexion refusée.");
    expect(hasButton(root, "Réessayer")).toBe(true);

    publish(store, { status: "failed", failure: "authorization_timed_out" });
    expect(root.textContent).toContain("La connexion a expiré.");
  });

  it("sets a connected tool's permission, « Demander » by default", async () => {
    const { root, sent, store } = await openAgenda({ "permission.update": { status: "accepted" } });
    publish(store, CONNECTED);
    const group = find(root, '[role=group][aria-label="events.create"]');
    expect(group.querySelector('[aria-pressed="true"]')?.textContent?.trim()).toBe("Demander");

    button(group, "Toujours").click();
    await settle();
    expect(sent.at(-1)).toEqual({
      type: "permission.update",
      settings: {
        revision: 2,
        rules: [{ tool: "events.create", argument: null, pattern: null, effect: "allow" }],
        protectedFolders: [],
        forbiddenFolders: [],
        folderDeletion: false,
      },
    });
  });

  it("reconnects by signing out then in, and disconnects", async () => {
    const { root, sent, store } = await openAgenda({
      "connection.connect": { status: "accepted" },
      "connection.disconnect": { status: "accepted" },
    });
    publish(store, CONNECTED);
    button(root, "Se reconnecter").click();
    await settle();
    await settle();
    expect(sent.slice(-2)).toEqual([
      { type: "connection.disconnect", connectionId: "c1" },
      { type: "connection.connect", connectionId: "c1" },
    ]);

    button(root, "Se déconnecter").click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "connection.disconnect", connectionId: "c1" });
  });

  it("removes a connection after a question, and says why when the core refuses", async () => {
    const { root, sent } = await openAgenda({ "connection.remove": { status: "accepted" } });
    button(root, "Retirer").click();
    flushSync();
    expect(find(root, ".confirm").textContent).toContain("Retirer Agenda ?");
    expect(sent.some((command) => command.type === "connection.remove")).toBe(false);

    button(find(root, ".confirm"), "Retirer").click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "connection.remove", connectionId: "c1" });
    expect(root.textContent).not.toContain("Agenda");
  });

  it("says why a connect was refused", async () => {
    const { root } = await openAgenda({
      "connection.connect": { status: "rejected", error: { code: "unknown_connection", connectionId: "c1" } },
    });
    button(root, "Se connecter").click();
    await settle();
    expect(find(root, ".card .refusal").textContent).toBe(texts.connections.refused.unknown);
  });

  it("drops a connection the core removed", async () => {
    const { root, store } = mount();
    await settle();
    publish(store, null);
    expect(root.textContent).not.toContain("Agenda");
  });

  it("reads a server's address, shows who signs in and the rights, then adds, connects and follows it", async () => {
    const added: ConnectionInfo = {
      connection: { id: "c2", name: "Notes", url: "https://notes.example/mcp", publisher: null },
      state: { status: "disconnected" },
    };
    const { root, sent, store } = mount({
      "connection.inspect": {
        status: "connection_metadata",
        metadata: {
          url: "https://notes.example/mcp",
          authorization: { issuer: "https://login.example", scopes: ["notes.read"], registration: "dynamic" },
        },
      },
      "connection.add": { status: "connection", connection: added },
      "connection.connect": { status: "accepted" },
    });
    await settle();
    button(root, "Ajouter une connexion").click();
    flushSync();
    const dialog = find<HTMLDialogElement>(root, "dialog");
    expect(HTMLDialogElement.prototype.showModal).toHaveBeenCalled();

    type(find<HTMLInputElement>(dialog, "input"), "notes.example");
    button(dialog, "Lire").click();
    await settle();
    expect(dialog.textContent).toContain(texts.connections.dialog.badUrl);
    expect(sent.some((command) => command.type === "connection.inspect")).toBe(false);

    type(find<HTMLInputElement>(dialog, "input"), "https://notes.example/mcp");
    button(dialog, "Lire").click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "connection.inspect", url: "https://notes.example/mcp" });
    expect(dialog.textContent).toContain("login.example");
    expect(dialog.textContent).toContain("notes.read");

    const [name] = dialog.querySelectorAll("input");
    expect(name.value).toBe("notes.example");
    type(name, "Notes");
    button(dialog, "Ajouter et se connecter").click();
    await settle();
    await settle();
    expect(sent.slice(-2)).toEqual([
      { type: "connection.add", name: "Notes", url: "https://notes.example/mcp", publisher: null },
      { type: "connection.connect", connectionId: "c2" },
    ]);
    expect(find(root, ".card h3").textContent).toBe("Notes");

    publish(store, { status: "authorizing" }, "c2");
    expect(dialog.textContent).toContain(texts.connections.authorizingHint);
    publish(store, { status: "failed", failure: "authorization_timed_out" }, "c2");
    expect(dialog.textContent).toContain("La connexion a expiré.");
    expect(hasButton(dialog, "Réessayer")).toBe(true);
    publish(store, CONNECTED, "c2");
    expect(dialog.textContent).toContain("Connectée : 1 outil.");

    button(dialog, "Terminer").click();
    flushSync();
    expect(root.querySelector("dialog")).toBeNull();
  });

  it("says an address already added, and a server Jarvis cannot sign in to", async () => {
    const { root } = mount({
      "connection.inspect": {
        status: "connection_metadata",
        metadata: {
          url: "https://agenda.example/mcp",
          authorization: { issuer: null, scopes: [], registration: "unsupported" },
        },
      },
    });
    await settle();
    button(root, "Ajouter une connexion").click();
    flushSync();
    const dialog = find<HTMLDialogElement>(root, "dialog");
    type(find<HTMLInputElement>(dialog, "input"), "https://agenda.example/mcp");
    button(dialog, "Lire").click();
    await settle();
    expect(dialog.textContent).toContain(texts.connections.failures.authorization_unsupported);
    expect(hasButton(dialog, "Ajouter et se connecter")).toBe(false);
  });

  it("says why a server could not be read", async () => {
    const { root } = mount({
      "connection.inspect": { status: "rejected", error: { code: "connection_failed", failure: "not_mcp" } },
    });
    await settle();
    button(root, "Ajouter une connexion").click();
    flushSync();
    const dialog = find<HTMLDialogElement>(root, "dialog");
    type(find<HTMLInputElement>(dialog, "input"), "https://example.com/");
    button(dialog, "Lire").click();
    await settle();
    expect(find(dialog, "[role=alert]").textContent).toBe(texts.connections.failures.not_mcp);
  });
});
