// @vitest-environment happy-dom
// A program installed on the computer, typed in the window that adds a
// connection: what `connection.add_local` receives, and how each refusal and
// failure reads.
import { flushSync } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { ConnectionFailure } from "../protocol/ConnectionFailure";
import type { ConnectionInfo } from "../protocol/ConnectionInfo";
import { HudStore } from "../stores/hud.svelte";
import { texts } from "../texts";
import { find, render } from "../ui/test/mount";
import { readDraft, type LocalDraft } from "./connect/local";
import FunctionsSection from "./FunctionsSection.svelte";

const RECORDED: ConnectionInfo = {
  connection: { kind: "local", id: "l1", name: "Notes", command: "npx", args: [], env: [] },
  state: { status: "disconnected" },
};

const ANSWERS: Partial<Record<Command["type"], CommandOutcome>> = {
  "plugin.list": { status: "plugins", plugins: [] },
  "connection.list": { status: "connections", connections: [] },
  "connection.catalogue": { status: "connection_catalogue", entries: [] },
  "connection.add_local": { status: "connection", connection: RECORDED },
  "connection.connect": { status: "accepted" },
  "connection.remove": { status: "accepted" },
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

function write(root: ParentNode, label: string, value: string): void {
  const named = [...root.querySelectorAll("label")].find((one) => one.textContent?.trim() === label);
  const field = root.querySelector<HTMLInputElement>(`[id="${named?.htmlFor ?? ""}"]`);
  if (field === null) throw new Error(`no field ${label}`);
  field.value = value;
  field.dispatchEvent(new Event("input", { bubbles: true }));
  flushSync();
}

/** The window that adds a connection, on its first step. */
async function opened(
  answers: Partial<Record<Command["type"], CommandOutcome>> = {},
  answering: (command: Command) => Promise<void> = async () => {},
) {
  const store = new HudStore({ now: () => 0 });
  const sent: Command[] = [];
  const all = { ...ANSWERS, ...answers };
  const send: Send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    await answering(command);
    return all[command.type] ?? { status: "rejected", error: { code: "unavailable", command: command.type } };
  });
  const root = render(FunctionsSection, { hud: store.state, send, nav: { open: vi.fn() } });
  await settle();
  button(root, texts.connections.add).click();
  await settle();
  return { dialog: find<HTMLDialogElement>(root, "dialog"), sent, store };
}

/** The choice of the list named `name`. */
function choice(root: ParentNode, name: string): HTMLElement {
  const found = [...root.querySelectorAll<HTMLElement>('[role="option"]')].find(
    (one) => one.querySelector(".title")?.textContent === name,
  );
  if (found === undefined) throw new Error(`no choice ${name}`);
  return found;
}

/** The form of a program, filled. */
async function filled(
  answers: Partial<Record<Command["type"], CommandOutcome>> = {},
  answering: (command: Command) => Promise<void> = async () => {},
) {
  const { dialog, sent, store } = await opened(answers, answering);
  button(dialog, texts.connections.local.open).click();
  await settle();
  write(dialog, texts.connections.dialog.name, "Notes");
  write(dialog, texts.connections.local.program, "npx");
  write(dialog, texts.connections.local.args, "-y\n\n@example/notes --verbose");
  return { dialog, sent, store };
}

async function add(dialog: HTMLElement): Promise<void> {
  button(dialog, texts.connections.local.add).click();
  await settle();
}

async function failing(failure: ConnectionFailure, answering?: (command: Command) => Promise<void>) {
  const window = await filled({}, answering);
  await add(window.dialog);
  window.store.receive({
    seq: 1,
    tsMs: 1,
    turnId: null,
    event: { type: "connection.state", connectionId: "l1", state: { status: "failed", failure } },
  });
  await settle();
  return window;
}

describe("a program installed on the computer", () => {
  beforeEach(() => {
    vi.spyOn(HTMLDialogElement.prototype, "showModal").mockImplementation(function (this: HTMLDialogElement) {
      this.setAttribute("open", "");
    });
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("sends one argument per line and the variables apart, then connects", async () => {
    const { dialog, sent } = await filled();
    button(dialog, texts.connections.local.addVariable).click();
    await settle();
    write(dialog, texts.connections.local.variableName(1), "NOTES_KEY");
    write(dialog, texts.connections.local.variableValue(1), "a value");
    await add(dialog);
    expect(sent.slice(-2)).toEqual([
      {
        type: "connection.add_local",
        name: "Notes",
        command: "npx",
        args: ["-y", "@example/notes --verbose"],
        env: [{ name: "NOTES_KEY", value: "a value" }],
      },
      { type: "connection.connect", connectionId: "l1" },
    ]);
  });

  it("says a refused confirmation added nothing", async () => {
    const { dialog, sent } = await filled({
      "connection.add_local": { status: "rejected", error: { code: "connection_not_confirmed" } },
    });
    await add(dialog);
    expect(dialog.textContent).toContain(texts.connections.local.notConfirmed);
    expect(sent.at(-1)?.type).toBe("connection.add_local");
  });

  it("brings a refusal into view, above the actions, each time", async () => {
    const scroll = vi.spyOn(HTMLElement.prototype, "scrollIntoView").mockImplementation(() => {});
    const { dialog } = await filled({
      "connection.add_local": { status: "rejected", error: { code: "unavailable", command: "connection.add_local" } },
    });
    await add(dialog);
    const shown = () => scroll.mock.contexts.filter((one) => (one as HTMLElement).querySelector('[role="alert"]'));
    expect(shown()).toHaveLength(1);
    await add(dialog);
    expect(shown()).toHaveLength(2);
  });

  it("says the program is already added, with the way to its page", async () => {
    const { dialog } = await filled({
      "connection.add_local": { status: "rejected", error: { code: "connection_exists", connectionId: "l9" } },
    });
    await add(dialog);
    expect(dialog.textContent).toContain(texts.connections.local.exists);
    expect(button(dialog, texts.connections.dialog.seePage)).toBeDefined();
  });

  it("offers the full path after a program not found, and keeps what was typed", async () => {
    const { dialog, sent } = await failing("command_not_found");
    expect(dialog.textContent).toContain(texts.connections.advice.command_not_found);
    button(dialog, texts.connections.local.change).click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "connection.remove", connectionId: "l1" });
    write(dialog, texts.connections.local.program, "/usr/local/bin/npx");
    await add(dialog);
    expect(sent.filter((command) => command.type === "connection.add_local").at(-1)).toMatchObject({
      command: "/usr/local/bin/npx",
      args: ["-y", "@example/notes --verbose"],
    });
  });

  it("keeps the failure on screen while the program is removed", async () => {
    let answer = (): void => {};
    const removal = new Promise<void>((resolve) => (answer = resolve));
    const { dialog, store } = await failing("command_not_found", async (command) => {
      if (command.type === "connection.remove") await removal;
    });
    button(dialog, texts.connections.local.change).click();
    store.receive({
      seq: 2,
      tsMs: 2,
      turnId: null,
      event: { type: "connection.state", connectionId: "l1", state: { status: "disconnected" } },
    });
    await settle();
    expect(dialog.textContent).toContain(texts.connections.advice.command_not_found);
    expect(dialog.textContent).not.toContain(texts.connections.connecting);
    answer();
    await settle();
    expect(button(dialog, texts.connections.local.add)).toBeDefined();
  });

  it("says the variables could not be kept, not a service's sentence", async () => {
    const { dialog } = await filled({
      "connection.add_local": { status: "rejected", error: { code: "connection_failed", failure: "vault_unavailable" } },
    });
    await add(dialog);
    expect(dialog.textContent).toContain(texts.connections.local.failures.vault_unavailable);
  });

  it("retries after a start that took too long, without speaking of a service", async () => {
    const { dialog, sent } = await failing("timed_out");
    const alert = find<HTMLElement>(dialog, '[role="alert"]').textContent;
    expect(alert).toContain("Le programme n'a pas répondu à temps");
    expect(alert).not.toMatch(/en ligne|service/i);
    button(dialog, texts.connections.retry).click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "connection.connect", connectionId: "l1" });
  });

  it("says Windows refused an argument", async () => {
    const { dialog } = await failing("argument_refused");
    expect(dialog.textContent).toContain("Windows refuse un des arguments");
  });
});

describe("a known program", () => {
  beforeEach(() => {
    vi.spyOn(HTMLDialogElement.prototype, "showModal").mockImplementation(function (this: HTMLDialogElement) {
      this.setAttribute("open", "");
    });
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it.each([
    ["Playwright", "npx", ["-y", "@playwright/mcp"]],
    ["Git", "uvx", ["mcp-server-git"]],
  ])("%s fills the form with its command, then adds it as a typed one", async (name, command, args) => {
    const { dialog, sent } = await opened();
    choice(dialog, name).click();
    await settle();
    expect(find<HTMLTextAreaElement>(dialog, "textarea").value).toBe(args.join("\n"));
    expect([...dialog.querySelectorAll("input")].map((input) => input.value)).toContain(command);
    expect(sent.some((one) => one.type === "connection.add_local")).toBe(false);
    await add(dialog);
    expect(sent).toContainEqual({ type: "connection.add_local", name, command, args, env: [] });
  });

  it("leads to its page once added", async () => {
    const connection: ConnectionInfo["connection"] = {
      kind: "local",
      id: "l2",
      name: "Mes dépôts",
      command: "uvx",
      args: ["mcp-server-git"],
      env: [],
    };
    const { dialog } = await opened({
      "connection.list": { status: "connections", connections: [{ ...RECORDED, connection }] },
    });
    expect(choice(dialog, "Git").textContent).toContain(texts.connections.dialog.added);
    choice(dialog, "Git").click();
    await settle();
    expect(button(dialog, texts.connections.dialog.seePage)).toBeDefined();
    expect(dialog.querySelector("textarea")).toBeNull();
  });
});

describe("what a form says before anything is sent", () => {
  const draft = (change: Partial<LocalDraft>): LocalDraft => ({
    name: "Notes",
    command: "npx",
    args: "",
    env: [],
    ...change,
  });
  const variable = { name: "KEY", value: "v" };

  it.each([
    ["bad_env_name", { env: [{ name: "1KEY", value: "v" }] }],
    ["duplicate_env", { env: [variable, variable] }],
    ["env_value_too_long", { env: [{ name: "KEY", value: "v".repeat(1281) }] }],
    ["too_many_env", { env: Array.from({ length: 33 }, (_, i) => ({ name: `K${i}`, value: "" })) }],
    ["program_too_long", { args: "é".repeat(1024) }],
  ])("%s", (problem, change) => {
    expect(readDraft(draft(change))).toEqual({ problem });
  });

  it("leaves out a row left empty", () => {
    expect(readDraft(draft({ env: [{ name: "", value: "" }] }))).toMatchObject({ command: { env: [] } });
  });
});
