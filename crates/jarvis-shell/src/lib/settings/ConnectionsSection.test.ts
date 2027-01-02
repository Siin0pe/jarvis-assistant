// @vitest-environment happy-dom
// The connections in « Fonctions », against a fake core: listed beside the
// plugins as « Connexion », each state of their page, connect, reconnect,
// disconnect and remove, their tools set as a plugin's. The window that
// adds one has its tests in `ConnectionDialog.test.ts`.
import { flushSync } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { AccountInfo } from "../protocol/AccountInfo";
import type { AccountState } from "../protocol/AccountState";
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
      name: { en: "Recherche web" },
      description: { en: "Cherche sur le web." },
      version: "0.1.0",
      api: "1",
      defaultEnabled: true,
      permissions: [],
      hosts: [],
      requires: [],
    },
    engine: { mcp: [], skills: null, tools: [] },
    front: null,
    settings: [],
  },
  state: { status: "running" },
};

const AGENDA: ConnectionInfo = {
  connection: { kind: "online", id: "c1", name: "Agenda", url: "https://agenda.example/mcp", publisher: "Exemple" },
  state: { status: "disconnected" },
};

const CONNECTED: ConnectionState = {
  status: "connected",
  tools: [{ name: "events.create", description: "Crée un événement.", effect: { changes: true, reversible: true, leaves: true, ask: "default" } }],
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

const ACCOUNT: AccountInfo = {
  pluginId: "jarvis.websearch",
  accountId: "echo",
  name: { en: "Echo account" },
  summary: { en: "Repeats a call. Requires an echo.", fr: "Répète un appel. Il faut un écho." },
  scopes: ["echo.read"],
  state: { status: "unlinked" },
};

const BASE: Answers = {
  "plugin.list": { status: "plugins", plugins: [WEB] },
  "connection.list": { status: "connections", connections: [AGENDA] },
  "permission.settings": PERMISSIONS,
};

function mount(answers: Answers = {}): { root: HTMLElement; sent: Command[]; store: HudStore } {
  const store = new HudStore({ now: () => 0 });
  const { send, sent } = core({ ...BASE, ...answers });
  const root = render(FunctionsSection, { hud: store.state, send, nav: { open: () => {} } });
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

function publishAccount(
  store: HudStore,
  state: AccountState,
  pluginId = "jarvis.websearch",
  accountId = "echo",
): void {
  const seq = (store.state.seq ?? 0) + 1;
  store.receive({ seq, tsMs: seq, turnId: null, event: { type: "account.state", pluginId, accountId, state } });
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
  const row = [...mounted.root.querySelectorAll<HTMLButtonElement>("button.choose")].find((one) =>
    one.textContent?.includes("Agenda"),
  );
  row?.click();
  flushSync();
  return mounted;
}

describe("connections in « Fonctions »", () => {
  beforeEach(() => {
    vi.spyOn(HTMLDialogElement.prototype, "showModal").mockImplementation(function (this: HTMLDialogElement) {
      this.setAttribute("open", "");
    });
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("lists a connection after the plugins, as « Connexion », counted on once connected", async () => {
    const { root, store } = mount();
    await settle();
    const rows = [...root.querySelectorAll(".row")];
    expect(rows.map((row) => row.querySelector(".title")?.textContent)).toEqual(["Recherche web", "Agenda"]);
    expect(rows[1].textContent).toContain("Connexion");
    expect(rows[1].textContent).toContain("Déconnectée");
    expect(root.textContent).toContain("1 activée sur 2");

    publish(store, CONNECTED);
    expect(root.textContent).toContain("2 activées sur 2");
    expect(root.querySelectorAll(".row")[1].textContent).toContain("Connexion · 1 outil");
    expect(root.querySelectorAll(".row")[1].textContent).toContain("Connectée");
    // The state sits outside the line's button, which still reads it out.
    const described = root.querySelectorAll(".row")[1].querySelector("button.choose")?.getAttribute("aria-describedby");
    expect(document.getElementById(described ?? "")?.textContent).toBe("Connectée");
  });

  it("reads a local program as a program, in the list and on its page", async () => {
    const notes: ConnectionInfo = {
      connection: { kind: "local", id: "l1", name: "Notes", command: "npx", args: [], env: [] },
      state: { status: "failed", failure: "timed_out" },
    };
    const { root } = mount({ "connection.list": { status: "connections", connections: [notes] } });
    await settle();
    const row = [...root.querySelectorAll<HTMLButtonElement>("button.choose")].find((one) =>
      one.textContent?.includes("Notes"),
    );
    expect(row?.textContent).toContain(texts.connections.local.failures.timed_out);

    row?.click();
    flushSync();
    expect(find(root, '.card .meta [data-tone="error"]').textContent).toBe(texts.connections.local.failures.timed_out);
    expect(find(root, ".card dt").textContent).toBe(texts.connections.local.program);
  });

  it("shows a disconnected connection's page and connects it", async () => {
    const { root, sent, store } = await openAgenda({ "connection.connect": { status: "accepted" } });
    expect(find(root, ".card").getAttribute("aria-label")).toBe("Agenda");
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
    expect(find(root, '.card .meta [data-tone="error"]').textContent).toBe("Connexion refusée.");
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
        rules: [{ tool: "events.create", effect: "allow" }],
        protectedFolders: [],
        forbiddenFolders: [],
        folderDeletion: false,
      },
    });
  });

  it("shows an unknown server's tool as « Demander » even with an old « Toujours » rule", async () => {
    const { root, store } = await openAgenda({
      "permission.settings": {
        status: "permission_settings",
        settings: {
          revision: 2,
          rules: [{ tool: "events.create", effect: "allow" }],
          protectedFolders: [],
          forbiddenFolders: [],
          folderDeletion: false,
        },
        dataFolder: "C:\\data",
      },
    });
    publish(store, {
      status: "connected",
      tools: [
        {
          name: "events.create",
          description: "Crée un événement.",
          effect: { changes: true, reversible: false, leaves: true, ask: "each-time" },
        },
      ],
    });
    const group = find(root, '[role=group][aria-label="events.create"]');
    expect(group.querySelector('[aria-pressed="true"]')?.textContent?.trim()).toBe("Demander");
    // Asked each time: « Toujours » is not offered.
    expect([...group.querySelectorAll("button")].map((one) => one.textContent?.trim())).toEqual(["Demander", "Jamais"]);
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
    expect(find(root, '.card [role="status"][data-tone="error"]').textContent).toBe(texts.connections.refused.unknown);
  });

  it("reads the connection list again when the core publishes an unknown connection id", async () => {
    const NOTES: ConnectionInfo = {
      connection: { kind: "online", id: "c2", name: "Notes", url: "https://notes.example/mcp", publisher: null },
      state: { status: "disconnected" },
    };
    let reads = 0;
    const send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
      if (command.type === "plugin.list") return { status: "plugins", plugins: [WEB] };
      if (command.type === "permission.settings") return PERMISSIONS;
      if (command.type === "connection.list") {
        reads += 1;
        return { status: "connections", connections: reads === 1 ? [AGENDA] : [AGENDA, NOTES] };
      }
      return { status: "rejected", error: { code: "unavailable", command: command.type } };
    });
    const store = new HudStore({ now: () => 0 });
    const root = render(FunctionsSection, { hud: store.state, send, nav: { open: () => {} } });
    await settle();
    expect(reads).toBe(1);
    expect(root.textContent).not.toContain("Notes");

    publish(store, { status: "disconnected" });
    await settle();
    expect(reads).toBe(1);

    publish(store, { status: "disconnected" }, "c2");
    await settle();
    expect(reads).toBe(2);
    expect(root.textContent).toContain("Notes");
  });

  it("drops a connection the core removed", async () => {
    const { root, store } = mount();
    await settle();
    publish(store, null);
    expect(root.textContent).not.toContain("Agenda");
  });

  it("says a linked account and a connected service will be read again without internet", async () => {
    const { root, store } = mount({ "account.list": { status: "accounts", accounts: [ACCOUNT] } });
    await settle();
    publish(store, CONNECTED);
    publishAccount(store, { status: "linked" });
    const rows = () => [...root.querySelectorAll("button.choose")].map((one) => one.textContent ?? "");
    const waiting = () => rows().filter((text) => text.includes(texts.connections.offline)).length;
    expect(waiting()).toBe(0);

    store.state.telemetry = {
      vramUsedMib: null,
      vramTotalMib: null,
      gpuPercent: null,
      gpuName: null,
      cpuPercent: null,
      online: false,
      tokensPerSecond: null,
      lastFirstTokenMs: null,
      lastFirstWordMs: null,
      contextUsedTokens: 0,
      contextMaxTokens: 32_768,
    };
    flushSync();
    expect(waiting()).toBe(2);
  });

  it("lists a plugin account under Connexions, links it and unlinks it", async () => {
    const { root, sent, store } = mount({
      "account.list": { status: "accounts", accounts: [ACCOUNT] },
      "account.link": { status: "accepted" },
      "account.unlink": { status: "accepted" },
    });
    await settle();
    const row = [...root.querySelectorAll<HTMLButtonElement>("button.choose")].find((one) =>
      one.textContent?.includes("Echo account"),
    );
    expect(row?.textContent).toContain("Compte");
    expect(row?.closest(".row")?.textContent).toContain("Déconnecté");
    row?.click();
    flushSync();
    expect(find(root, ".card .scopes").textContent).toContain("echo.read");
    expect(find(root, ".card .summary").textContent).toBe("Répète un appel. Il faut un écho.");

    button(root, "Se connecter").click();
    await settle();
    expect(sent.at(-1)).toEqual({
      type: "account.link",
      pluginId: "jarvis.websearch",
      accountId: "echo",
    });

    publishAccount(store, { status: "linked" });
    expect(find(root, ".card .meta").textContent).toContain("Connecté");

    button(root, "Se déconnecter").click();
    await settle();
    expect(sent.at(-1)).toEqual({
      type: "account.unlink",
      pluginId: "jarvis.websearch",
      accountId: "echo",
    });
  });
});
