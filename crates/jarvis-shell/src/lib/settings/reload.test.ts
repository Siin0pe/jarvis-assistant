// @vitest-environment happy-dom
// Re-reading settings lists after a snapshot with lost events (`HudState.reloaded`):
// `FunctionsSection`, `ConnectionDialog` and `ModelsFolderRow` refresh without
// flashing loading, forget optimistic switch memory, and ignore stale answers.
import { flushSync } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { CatalogueEntry } from "../protocol/CatalogueEntry";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { ConnectionInfo } from "../protocol/ConnectionInfo";
import type { Feed } from "../protocol/Feed";
import type { ModelsFolderState } from "../protocol/ModelsFolderState";
import type { PluginInfo } from "../protocol/PluginInfo";
import { volumeText } from "../screens/volume";
import { HudStore } from "../stores/hud.svelte";
import type { Snapshot } from "../stores/source";
import { texts } from "../texts";
import { find, render } from "../ui/test/mount";
import FunctionsSection from "./FunctionsSection.svelte";
import ModelsFolderRow from "./ModelsFolderRow.svelte";

const feeds = import.meta.glob<Feed>("../protocol/fixtures/feed/*.json", { import: "default", eager: true });

function snapshot(missed: number, seq: number, tsMs: number): Snapshot {
  const feed = feeds["../protocol/fixtures/feed/snapshot_mid_turn.json"];
  if (feed?.kind !== "snapshot") throw new Error("no snapshot fixture");
  return { ...feed, missed, seq, tsMs };
}

const plugin = (id: string, name: string, status: PluginInfo["state"]): PluginInfo => ({
  manifest: {
    plugin: {
      id,
      name: { en: name },
      description: { en: `${name}.` },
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
  state: status,
});

const GMAIL: CatalogueEntry = {
  id: "gmail",
  name: { en: "Gmail", fr: "Gmail" },
  connectionName: "Gmail",
  publisher: "Google",
  url: "https://gmailmcp.googleapis.com/mcp/v1",
  reads: ["mail"],
  changes: ["write_drafts"],
  signIn: "client_of_jarvis",
  summary: { en: "Your e-mails", fr: "Tes mails" },
  icon: "M3 6h18v13H3z",
  link: {
    title: { en: "Link your Gmail mailbox", fr: "Lier ta boîte Gmail" },
    gives: { en: "Read your e-mails", fr: "Lire tes mails" },
    action: { en: "Link my mailbox", fr: "Lier ma boîte" },
  },
};

const connection = (id: string, name: string, state: ConnectionInfo["state"]): ConnectionInfo => ({
  connection: { kind: "online", id, name, url: GMAIL.url, publisher: "Google" },
  state,
});

const PERMISSIONS: CommandOutcome = {
  status: "permission_settings",
  settings: { revision: 1, rules: [], protectedFolders: [], forbiddenFolders: [], folderDeletion: false },
  dataFolder: "C:\\data",
};

async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

function button(root: ParentNode, label: string): HTMLButtonElement {
  const found = [...root.querySelectorAll("button")].find((one) => one.textContent?.trim() === label);
  if (found === undefined) throw new Error(`no button ${label}`);
  return found;
}

describe("FunctionsSection after lost events", () => {
  it("refreshes plugins and connections without flashing loading, forgets accepted switches, and ignores stale answers", async () => {
    const store = new HudStore({ now: () => 0 });
    const webRunning = plugin("jarvis.websearch", "Recherche web", { status: "running" });
    const webFailed = plugin("jarvis.websearch", "Recherche web", { status: "failed", reason: "crashed" });
    const filesDisabled = plugin("jarvis.files", "Fichiers", { status: "disabled" });
    const filesRunning = plugin("jarvis.files", "Fichiers", { status: "running" });
    const gmailConnected = connection("c1", "Gmail", { status: "connected", tools: [] });

    const pluginQueue: Array<() => Promise<CommandOutcome>> = [
      async () => ({ status: "plugins", plugins: [webRunning, filesDisabled] }),
    ];
    const connectionQueue: Array<() => Promise<CommandOutcome>> = [
      async () => ({ status: "connections", connections: [gmailConnected] }),
    ];
    let pluginCalls = 0;
    let connectionCalls = 0;

    const send: Send = async (command: Command): Promise<CommandOutcome> => {
      if (command.type === "plugin.list") {
        pluginCalls += 1;
        return (pluginQueue.shift() ?? (async () => ({ status: "plugins", plugins: [webRunning, filesDisabled] })))();
      }
      if (command.type === "connection.list") {
        connectionCalls += 1;
        return (connectionQueue.shift() ?? (async () => ({ status: "connections", connections: [] })))();
      }
      if (command.type === "permission.settings") return PERMISSIONS;
      if (command.type === "plugin.enable") return { status: "accepted" };
      return { status: "rejected", error: { code: "unavailable", command: command.type } };
    };

    const root = render(FunctionsSection, { hud: store.state, send, nav: { open: () => {} } });
    await settle();
    expect(pluginCalls).toBe(1);
    expect(connectionCalls).toBe(1);
    expect(root.textContent).toContain("Gmail");

    // Accepting a switch stores `asked["jarvis.files"]` with `seen: undefined`.
    const filesItem = root.querySelectorAll(".item")[1];
    find<HTMLInputElement>(filesItem, "input[role=switch]").click();
    await settle();
    expect(find<HTMLInputElement>(root.querySelectorAll(".item")[1], "input[role=switch]").checked).toBe(true);

    // A snapshot with no lost events does not re-read either list.
    store.reload(snapshot(0, 10, 1_000));
    flushSync();
    await settle();
    expect(pluginCalls).toBe(1);
    expect(connectionCalls).toBe(1);

    // Lag #1 starts slow reads; lag #2 starts newer reads that finish first.
    let resolveStalePlugins: (outcome: CommandOutcome) => void = () => {};
    let resolveStaleConnections: (outcome: CommandOutcome) => void = () => {};
    pluginQueue.push(
      () => new Promise<CommandOutcome>((resolve) => (resolveStalePlugins = resolve)),
      async () => ({ status: "plugins", plugins: [webFailed, filesDisabled] }),
    );
    connectionQueue.push(
      () => new Promise<CommandOutcome>((resolve) => (resolveStaleConnections = resolve)),
      async () => ({ status: "connections", connections: [] }),
    );

    store.reload(snapshot(5, 20, 2_000));
    flushSync();
    // Refreshing keeps the list mounted without flashing the loading text.
    expect(root.textContent).not.toContain(texts.functions.loading);
    expect(root.querySelectorAll(".item").length).toBeGreaterThan(0);
    expect(pluginCalls).toBe(2);
    expect(connectionCalls).toBe(2);

    store.reload(snapshot(3, 30, 3_000));
    flushSync();
    await settle();
    expect(pluginCalls).toBe(3);
    expect(connectionCalls).toBe(3);
    // `asked` was cleared, so clearing `hud.plugins` does not resurrect the old switch.
    expect(find<HTMLInputElement>(root.querySelectorAll(".item")[1], "input[role=switch]").checked).toBe(false);
    expect(find(root, ".item .detail").classList.contains("problem")).toBe(true);
    expect(root.textContent).not.toContain("Gmail");

    // Stale answers from lag #1 arrive last and must not overwrite the newer lists.
    resolveStalePlugins({ status: "plugins", plugins: [webRunning, filesRunning] });
    resolveStaleConnections({ status: "connections", connections: [gmailConnected] });
    await settle();
    expect(find<HTMLInputElement>(root.querySelectorAll(".item")[1], "input[role=switch]").checked).toBe(false);
    expect(find(root, ".item .detail").classList.contains("problem")).toBe(true);
    expect(root.textContent).not.toContain("Gmail");
  });
});

describe("FunctionsSection when the re-read fails", () => {
  it("says so instead of showing the states read before the lag", async () => {
    const store = new HudStore({ now: () => 0 });
    let reachable = true;
    const send: Send = async (command: Command): Promise<CommandOutcome> => {
      if (command.type === "plugin.list") {
        if (!reachable) throw new Error("no core");
        return { status: "plugins", plugins: [plugin("jarvis.files", "Fichiers", { status: "running" })] };
      }
      if (command.type === "connection.list") return { status: "connections", connections: [] };
      if (command.type === "permission.settings") return PERMISSIONS;
      return { status: "rejected", error: { code: "unavailable", command: command.type } };
    };
    const root = render(FunctionsSection, { hud: store.state, send, nav: { open: () => {} } });
    await settle();

    reachable = false;
    store.reload(snapshot(5, 20, 2_000));
    flushSync();
    await settle();
    expect(root.textContent).toContain(texts.functions.loadFailed);
    expect(root.querySelectorAll(".item").length).toBe(0);
  });
});

describe("ConnectionDialog after lost events", () => {
  beforeEach(() => {
    vi.spyOn(HTMLDialogElement.prototype, "showModal").mockImplementation(function (this: HTMLDialogElement) {
      this.setAttribute("open", "");
    });
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  async function waitForSignIn(afterLag: ConnectionInfo["state"]) {
    const store = new HudStore({ now: () => 0 });
    const added = connection("c2", "Gmail", { status: "disconnected" });
    let listCalls = 0;
    const send: Send = async (command: Command): Promise<CommandOutcome> => {
      if (command.type === "plugin.list") return { status: "plugins", plugins: [] };
      if (command.type === "connection.list") {
        listCalls += 1;
        return {
          status: "connections",
          connections: listCalls === 1 ? [] : [{ ...added, state: afterLag }],
        };
      }
      if (command.type === "connection.catalogue") return { status: "connection_catalogue", entries: [GMAIL] };
      if (command.type === "connection.add") return { status: "connection", connection: added };
      if (command.type === "connection.connect") return { status: "accepted" };
      return { status: "rejected", error: { code: "unavailable", command: command.type } };
    };

    const root = render(FunctionsSection, { hud: store.state, send, nav: { open: () => {} } });
    await settle();
    button(root, texts.connections.add).click();
    await settle();
    const dialog = () => find<HTMLDialogElement>(root, "dialog");
    const field = find<HTMLInputElement>(dialog(), 'input[role="combobox"]');
    field.value = "gmail";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    await settle();
    field.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }));
    await settle();
    button(dialog(), texts.connections.connect).click();
    await settle();
    return { store, dialog };
  }

  it("reads the re-read list to show connected when connection.state was lost", async () => {
    const { store, dialog } = await waitForSignIn({ status: "connected", tools: [] });
    store.reload(snapshot(5, 20, 2_000));
    flushSync();
    await settle();
    expect(dialog().querySelector('[role="status"]')?.textContent).toBe("C'est prêt");
  });

  it("reads the re-read list to show a failure when connection.state was lost", async () => {
    const { store, dialog } = await waitForSignIn({ status: "failed", failure: "authorization_refused" });
    store.reload(snapshot(5, 20, 2_000));
    flushSync();
    await settle();
    expect(dialog().textContent).toContain(texts.connections.advice.authorization_refused);
    expect(button(dialog(), texts.connections.retry)).toBeDefined();
  });
});

describe("ModelsFolderRow after lost events", () => {
  const folder = (path: string, moving: ModelsFolderState["moving"] = { phase: "idle" }): ModelsFolderState => ({
    folder: {
      folder: path,
      sizeBytes: 1_500_000_000,
      freeBytes: 250_000_000_000,
      present: true,
      isDefault: path === "/data/Jarvis/models",
    },
    moving,
  });

  const checkOutcome = (state: ModelsFolderState): CommandOutcome => ({
    status: "models_folder",
    check: { state, destination: null },
  });

  const moving = (doneBytes: number) =>
    folder("/data/Jarvis/models", {
      phase: "moving",
      destination: "/new/Jarvis/models",
      doneBytes,
      totalBytes: 1_500_000_000,
    });

  const moveEvent = (state: ModelsFolderState) => ({
    seq: 40,
    tsMs: 4_000,
    turnId: null,
    event: { type: "modelsFolder.state" as const, state },
  });

  it("lets the first check replace the event stored before the row opened", async () => {
    const store = new HudStore({ now: () => 0 });
    store.receive(moveEvent(folder("/old/Jarvis/models")));
    const send: Send = async () => checkOutcome(folder("/data/Jarvis/models"));
    const root = render(ModelsFolderRow, { hud: store.state, send });
    await settle();
    expect(root.textContent).toContain("/data/Jarvis/models");
    expect(root.textContent).not.toContain("/old/Jarvis/models");
  });

  it("keeps a newer event over the answer of a check still on its way", async () => {
    const store = new HudStore({ now: () => 0 });
    let resolveCheck: (outcome: CommandOutcome) => void = () => {};
    const queue: Array<() => Promise<CommandOutcome>> = [
      async () => checkOutcome(folder("/data/Jarvis/models")),
      () => new Promise<CommandOutcome>((resolve) => (resolveCheck = resolve)),
    ];
    const send: Send = async () => (queue.shift() ?? (async () => ({ status: "accepted" as const })))();
    const root = render(ModelsFolderRow, { hud: store.state, send });
    await settle();

    store.reload(snapshot(5, 20, 2_000));
    flushSync();
    store.receive(moveEvent(folder("/new/Jarvis/models")));
    flushSync();
    resolveCheck(checkOutcome(moving(500_000_000)));
    await settle();
    expect(root.textContent).toContain("/new/Jarvis/models");
    expect(root.textContent).not.toContain(texts.modelsFolder.moving("/new/Jarvis/models"));
  });

  it("keeps the space line of a move still under way when it re-reads", async () => {
    const store = new HudStore({ now: () => 0 });
    const destination = {
      folder: "/new/Jarvis/models",
      neededBytes: 1_500_000_000,
      freeBytes: 500_000_000_000,
      failure: null,
    };
    let checks = 0;
    const send: Send = async (command: Command): Promise<CommandOutcome> => {
      if (command.type !== "modelsFolder.check") return { status: "accepted" };
      checks += 1;
      if (checks === 1) return checkOutcome(folder("/data/Jarvis/models"));
      if (checks === 2) {
        return { status: "models_folder", check: { state: folder("/data/Jarvis/models"), destination } };
      }
      return checkOutcome(moving(900_000_000));
    };
    const root = render(ModelsFolderRow, { hud: store.state, send, pick: async () => destination.folder });
    await settle();
    button(root, texts.modelsFolder.move).click();
    await settle();
    const line = texts.modelsFolder.places(volumeText(destination.neededBytes), volumeText(destination.freeBytes));
    store.receive(moveEvent(moving(500_000_000)));
    flushSync();
    const before = root.textContent;

    store.reload(snapshot(5, 50, 5_000));
    flushSync();
    await settle();
    expect(checks).toBe(3);
    expect(before).toContain(line);
    expect(root.textContent).toContain(line);
  });

  it("re-reads without flashing loading and ignores stale answers after lost events", async () => {
    const store = new HudStore({ now: () => 0 });
    const initial = folder("/data/Jarvis/models");
    const stale = folder("/stale/Jarvis/models");
    const moved = folder("/new/Jarvis/models");

    const queue: Array<() => Promise<CommandOutcome>> = [async () => checkOutcome(initial)];
    let checkCalls = 0;
    const send: Send = async (command: Command): Promise<CommandOutcome> => {
      if (command.type === "modelsFolder.check") {
        checkCalls += 1;
        return (queue.shift() ?? (async () => checkOutcome(initial)))();
      }
      return { status: "accepted" };
    };

    const root = render(ModelsFolderRow, { hud: store.state, send });
    await settle();
    expect(checkCalls).toBe(1);
    expect(root.textContent).toContain("/data/Jarvis/models");

    // A move starts via event.
    store.receive({
      seq: 1,
      tsMs: 100,
      turnId: null,
      event: {
        type: "modelsFolder.state",
        state: folder("/data/Jarvis/models", {
          phase: "moving",
          destination: "/new/Jarvis/models",
          doneBytes: 500_000_000,
          totalBytes: 1_500_000_000,
        }),
      },
    });
    flushSync();
    expect(root.textContent).toContain("Déplacement vers /new/Jarvis/models…");

    // A snapshot without lost events does not re-read the folder.
    store.reload(snapshot(0, 10, 1_000));
    flushSync();
    await settle();
    expect(checkCalls).toBe(1);
    expect(root.textContent).toContain("Déplacement vers /new/Jarvis/models…");

    // Lag #1 starts a slow check; lag #2 starts a newer check that resolves first.
    let resolveStale: (outcome: CommandOutcome) => void = () => {};
    queue.push(
      () => new Promise<CommandOutcome>((resolve) => (resolveStale = resolve)),
      async () => checkOutcome(moved),
    );

    store.reload(snapshot(5, 20, 2_000));
    flushSync();
    expect(checkCalls).toBe(2);
    expect(root.textContent).not.toContain(texts.modelsFolder.loading);

    store.reload(snapshot(3, 30, 3_000));
    flushSync();
    await settle();
    expect(checkCalls).toBe(3);
    expect(root.textContent).toContain("/new/Jarvis/models");
    expect(root.textContent).not.toContain("Déplacement vers /new/Jarvis/models…");

    // The older check from lag #1 resolves last and is ignored.
    resolveStale(checkOutcome(stale));
    await settle();
    expect(root.textContent).toContain("/new/Jarvis/models");
    expect(root.textContent).not.toContain("/stale/Jarvis/models");
  });
});
