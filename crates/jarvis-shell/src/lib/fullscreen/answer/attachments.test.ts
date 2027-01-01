// @vitest-environment happy-dom
// Files and pastes in the keyboard entry: what the request carries, and what
// a paste does with a text, an image and any other file.
import { flushSync } from "svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Send } from "../../bridge/send";
import { systemClock } from "../../clock";
import type { Command } from "../../protocol/Command";
import type { CommandOutcome } from "../../protocol/CommandOutcome";
import { apply, initialState } from "../../stores/hud";
import { find, render } from "../../ui/test/mount";
import Answer from "./Answer.svelte";
import Composer from "./Composer.svelte";
import { pushToTalk } from "../microphone/hold";

const system = vi.hoisted(() => ({ open: vi.fn(), invoke: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: system.open }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: system.invoke }));

const COURSE = "C:\\Users\\me\\Documents\\cours.pdf";
const PHOTO = "/home/me/Images/photo.png";

beforeEach(() => {
  for (const call of Object.values(system)) call.mockReset();
});

function mountComposer(draft?: string, answer: CommandOutcome = { status: "turn_started", turnId: "t2" }) {
  const sent: Command[] = [];
  const send = vi.fn<Send>(async (command) => {
    sent.push(command);
    return answer;
  });
  const props = { turn: null, speaking: false, listening: false, send, ready: true, draft };
  const voice = { mode: "listen" as const, voice: { state: "ready" as const }, hold: pushToTalk(send) };
  return { root: render(Composer, { ...props, ...voice }), sent };
}

function chips(root: HTMLElement): string[] {
  return [...root.querySelectorAll("li")].map((chip) => chip.getAttribute("title") ?? "");
}

function submit(root: HTMLElement): void {
  find(root, "input, textarea").dispatchEvent(
    new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
  );
}

function button(root: HTMLElement, name: string): HTMLButtonElement {
  const found = [...root.querySelectorAll("button")].find(
    (b) => b.getAttribute("aria-label") === name || b.textContent?.trim() === name,
  );
  if (found === undefined) throw new Error(`no button « ${name} »`);
  return found;
}

/** Pastes `text` and `files` on `target`; whether the entry took it from the browser. */
function paste(target: EventTarget, text: string, files: Blob[] = []): boolean {
  const event = new Event("paste", { bubbles: true, cancelable: true });
  Object.defineProperty(event, "clipboardData", { value: { files, getData: () => text } });
  target.dispatchEvent(event);
  flushSync();
  return event.defaultPrevented;
}

/** Waits for the entry to be done with the clipboard and the system's dialogs. */
async function idle(root: HTMLElement): Promise<void> {
  await vi.waitFor(() => expect(button(root, "Joindre des fichiers").getAttribute("aria-disabled")).toBe("false"));
}

const png = () => new Blob(["image"], { type: "image/png" });

describe("the files of a request", () => {
  it("are sent as paths beside the text, each once", async () => {
    const { root, sent } = mountComposer("Compare");
    system.open.mockResolvedValueOnce([COURSE, PHOTO]).mockResolvedValueOnce([PHOTO]);
    button(root, "Joindre des fichiers").click();
    await vi.waitFor(() => expect(chips(root)).toEqual([COURSE, PHOTO]));
    button(root, "Joindre des fichiers").click();
    await vi.waitFor(() => expect(system.open).toHaveBeenCalledTimes(2));
    await idle(root);
    expect(root.textContent).toContain("cours.pdf");
    submit(root);
    await vi.waitFor(() =>
      expect(sent).toEqual([{ type: "turn.submit", text: "Compare", attachments: [COURSE, PHOTO] }]),
    );
    // The next request starts without them.
    await vi.waitFor(() => expect(chips(root)).toEqual([]));
    expect(find<HTMLInputElement>(root, "input").value).toBe("");
  });

  it("can be sent alone, with no word the user did not write", async () => {
    const { root, sent } = mountComposer("");
    system.open.mockResolvedValueOnce([COURSE]);
    button(root, "Joindre des fichiers").click();
    await vi.waitFor(() => expect(chips(root)).toEqual([COURSE]));
    submit(root);
    await vi.waitFor(() =>
      expect(sent).toEqual([{ type: "turn.submit", text: "", attachments: [COURSE] }]),
    );
  });

  it("can be taken off, and a request with none has no list", async () => {
    const { root, sent } = mountComposer("Bonjour");
    system.open.mockResolvedValueOnce([COURSE]);
    button(root, "Joindre des fichiers").click();
    await vi.waitFor(() => expect(chips(root)).toEqual([COURSE]));
    button(root, "Retirer cours.pdf").click();
    flushSync();
    submit(root);
    await vi.waitFor(() => expect(sent).toEqual([{ type: "turn.submit", text: "Bonjour", attachments: null }]));
  });

  it("stay with the text when the core refuses, with its reason", async () => {
    const reason = "Je prends 10 fichiers au plus par demande.";
    const { root } = mountComposer("Compare", { status: "rejected", error: { code: "invalid_argument", reason } });
    system.open.mockResolvedValueOnce([COURSE]);
    button(root, "Joindre des fichiers").click();
    await vi.waitFor(() => expect(chips(root)).toEqual([COURSE]));
    submit(root);
    await vi.waitFor(() => expect(root.querySelector("[role=alert]")?.textContent).toBe(reason));
    expect(chips(root)).toEqual([COURSE]);
    expect(find<HTMLInputElement>(root, "input").value).toBe("Compare");
  });

  it("show by name under the request they came with", () => {
    const state = initialState();
    apply(state, {
      seq: 1,
      tsMs: 0,
      turnId: "t",
      event: { type: "turn.started", lang: "fr", input: { source: "text", text: "Compare", attachments: [COURSE] } },
    });
    const root = render(Answer, { turn: state.turn, clock: systemClock });
    expect(find(root, ".request").textContent).toContain("cours.pdf");
    expect(root.querySelector(".request button")).toBeNull();
  });

  it("show alone when they came with no text", () => {
    const state = initialState();
    const input = { source: "text" as const, text: "", attachments: [COURSE] };
    apply(state, { seq: 1, tsMs: 0, turnId: "t", event: { type: "turn.started", lang: "fr", input } });
    const root = render(Answer, { turn: state.turn, clock: systemClock });
    expect(find(root, ".request").textContent).toContain("cours.pdf");
    expect(root.querySelector(".request p")).toBeNull();
  });
});

describe("a paste", () => {
  it("puts the text in the field, and sends nothing", async () => {
    const { root, sent } = mountComposer();
    expect(paste(document.body, "Bonjour")).toBe(true);
    await vi.waitFor(() => expect(find<HTMLInputElement>(root, "input").value).toBe("Bonjour"));
    expect(sent).toEqual([]);
  });

  it("leaves a line pasted in the field, or in another field, to the browser", () => {
    const { root } = mountComposer("");
    expect(paste(find(root, "input"), "Bonjour")).toBe(false);
    const other = document.createElement("input");
    document.body.append(other);
    expect(paste(other, "a\nb")).toBe(false);
  });

  it("keeps its lines, and Enter still sends", async () => {
    const { root, sent } = mountComposer();
    paste(document.body, "A\r\n  B");
    await vi.waitFor(() => expect(find<HTMLTextAreaElement>(root, "textarea").value).toBe("A\n  B"));
    const enter = (shiftKey: boolean) =>
      find(root, "textarea").dispatchEvent(
        new KeyboardEvent("keydown", { key: "Enter", shiftKey, bubbles: true, cancelable: true }),
      );
    await idle(root);
    enter(true);
    expect(sent).toEqual([]);
    enter(false);
    await vi.waitFor(() => expect(sent).toEqual([{ type: "turn.submit", text: "A\n  B", attachments: null }]));
  });

  it("takes the text of a copy that also holds its picture, as Word's", async () => {
    const { root } = mountComposer();
    paste(document.body, "Total", [png()]);
    await vi.waitFor(() => expect(find<HTMLInputElement>(root, "input").value).toBe("Total"));
    expect(system.invoke).not.toHaveBeenCalled();
  });

  it("has the shell save an image where the user says, and attaches it", async () => {
    const { root } = mountComposer();
    system.invoke.mockResolvedValueOnce(PHOTO);
    paste(document.body, "", [png()]);
    await vi.waitFor(() => expect(chips(root)).toEqual([PHOTO]));
    expect(system.invoke).toHaveBeenCalledExactlyOnceWith("save_image", new TextEncoder().encode("image"));
  });

  it("attaches nothing when the dialog is closed", async () => {
    const { root } = mountComposer();
    system.invoke.mockResolvedValueOnce(null);
    paste(document.body, "", [png()]);
    await idle(root);
    expect(chips(root)).toEqual([]);
  });

  it("says so when the image could not be saved", async () => {
    const { root } = mountComposer();
    system.invoke.mockRejectedValueOnce("no space left");
    paste(document.body, "", [png()]);
    await vi.waitFor(() => expect(root.querySelector("[role=alert]")?.textContent).toContain("un autre dossier"));
    expect(chips(root)).toEqual([]);
  });

  it("points to « + » for any other file", async () => {
    const { root } = mountComposer();
    paste(document.body, "", [new Blob(["%PDF"], { type: "application/pdf" })]);
    await vi.waitFor(() => expect(root.querySelector("[role=alert]")?.textContent).toContain("Joins ce fichier"));
    expect(system.invoke).not.toHaveBeenCalled();
  });
});

describe("the entry while a dialog is open", () => {
  it("does not offer to send", async () => {
    const { root, sent } = mountComposer("Compare");
    let close: (paths: string[]) => void = () => {};
    system.open.mockReturnValueOnce(new Promise<string[]>((resolve) => (close = resolve)));
    button(root, "Joindre des fichiers").click();
    flushSync();
    expect(button(root, "Envoyer").getAttribute("aria-disabled")).toBe("true");
    close([]);
    await idle(root);
    expect(button(root, "Envoyer").hasAttribute("aria-disabled")).toBe(false);
    expect(sent).toEqual([]);
  });

  it("is one line again once several are emptied by hand", async () => {
    const { root } = mountComposer();
    paste(document.body, "A\nB");
    await vi.waitFor(() => expect(root.querySelector("textarea")).not.toBeNull());
    const area = find<HTMLTextAreaElement>(root, "textarea");
    area.value = "";
    area.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    expect(root.querySelector("textarea")).toBeNull();
  });
});
