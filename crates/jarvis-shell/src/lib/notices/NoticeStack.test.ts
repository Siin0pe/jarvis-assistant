// @vitest-environment happy-dom
// The notices by the orb and on the full screen: what they show, what they
// send, and that nothing takes the focus.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Command } from "../protocol/Command";
import type { Notice } from "../protocol/Notice";
import type { UpdateState } from "../protocol/UpdateState";
import { find, render } from "../ui/test/mount";
import NoticeStack from "./NoticeStack.svelte";
import type { ClosedVersion } from "./update";

function notice(id: string, extra: Partial<Notice> = {}): Notice {
  return { id, pluginId: null, level: "info", text: `texte ${id}`, spoken: false, actions: [], ...extra };
}

const reminder = notice("r", {
  pluginId: "jarvis.reminders",
  actions: [{ label: "C'est fait", tool: "reminders.done", arguments: { id: "rem-2" } }],
});

function fakeSend() {
  const sent: Command[] = [];
  const send = vi.fn(async (command: Command) => {
    sent.push(command);
    return { status: "accepted" } as const;
  });
  return { send, sent };
}

describe("NoticeStack", () => {
  it("is a polite live region, there before any notice", () => {
    const region = find(render(NoticeStack, { notices: [] }), "section");
    expect(region.getAttribute("aria-live")).toBe("polite");
    expect(region.getAttribute("aria-label")).toBe("Messages de Jarvis");
  });

  it("names a warning and an error in words, not by color alone, and no other level", () => {
    const root = render(NoticeStack, {
      notices: [
        notice("s", { level: "success" }),
        notice("w", { level: "warning" }),
        notice("e", { level: "error" }),
      ],
    });
    expect([...root.querySelectorAll(".level")].map((p) => p.textContent)).toEqual(["Erreur", "Attention"]);
    expect(render(NoticeStack, { notices: [notice("i")] }).querySelector(".level")).toBeNull();
  });

  it("shows three whole, the newest first, then counts the older ones", () => {
    const root = render(NoticeStack, { notices: ["a", "b", "c", "d"].map((id) => notice(id)) });
    expect([...root.querySelectorAll(".text")].map((p) => p.textContent)).toEqual(["texte d", "texte c", "texte b"]);
    expect(find(root, "section > :last-child").textContent).toBe("1 autre message");
  });

  it("asks the core to close a notice, and leaves it until the core does", () => {
    const { send, sent } = fakeSend();
    const root = render(NoticeStack, { notices: [notice("a")], send });
    find(root, "button.dismiss").click();
    expect(sent).toEqual([{ type: "notice.dismiss", id: "a" }]);
    expect(find(root, "button.dismiss").getAttribute("aria-label")).toBe("Fermer : texte a");
    flushSync();
    expect(root.querySelector(".notice")).not.toBeNull();
  });

  it("runs a plugin's button only where actions are allowed", () => {
    const { send, sent } = fakeSend();
    const orb = render(NoticeStack, { notices: [reminder], send });
    expect(orb.querySelector(".actions")).toBeNull();

    const full = render(NoticeStack, { notices: [reminder], send, actions: true });
    find(full, ".actions button").click();
    expect(sent).toEqual([
      {
        type: "tool.run",
        pluginId: "jarvis.reminders",
        tool: "reminders.done",
        arguments: { id: "rem-2" },
        label: "C'est fait",
      },
    ]);
  });

  it("shows no button without a way to the core", () => {
    const root = render(NoticeStack, { notices: [reminder], actions: true });
    expect(root.querySelector("button")).toBeNull();
  });

  it("never takes the focus when a notice arrives", () => {
    const before = document.activeElement;
    render(NoticeStack, { notices: [notice("a")], send: fakeSend().send });
    expect(document.activeElement).toBe(before);
  });

  it("renders two buttons that share a label", () => {
    const twice = notice("t", {
      pluginId: "jarvis.reminders",
      actions: [
        { label: "OK", tool: "a", arguments: {} },
        { label: "OK", tool: "b", arguments: {} },
      ],
    });
    const root = render(NoticeStack, { notices: [twice], send: fakeSend().send, actions: true });
    expect(root.querySelectorAll(".actions button")).toHaveLength(2);
  });

  it("sends a button's tool once while the core has not answered", async () => {
    let answer: (o: { status: "accepted" }) => void = () => {};
    const send = vi.fn(() => new Promise<{ status: "accepted" }>((r) => (answer = r)));
    const root = render(NoticeStack, { notices: [reminder], send, actions: true });
    const button = find(root, ".actions button");
    button.click();
    flushSync();
    // The button waits with `aria-disabled`, never `disabled`: a button
    // disabled as it is pressed throws its focus to `<body>`.
    expect(button.getAttribute("aria-disabled")).toBe("true");
    expect(button.hasAttribute("disabled")).toBe(false);
    find(root, ".actions button").click();
    expect(send).toHaveBeenCalledTimes(1);
    answer({ status: "accepted" });
    await Promise.resolve();
    await Promise.resolve();
    flushSync();
    expect(button.getAttribute("aria-disabled")).not.toBe("true");
    find(root, ".actions button").click();
    expect(send).toHaveBeenCalledTimes(2);
  });

  it("marks the dismiss button as waiting without disabling it", async () => {
    let answer: (o: { status: "accepted" }) => void = () => {};
    const send = vi.fn(() => new Promise<{ status: "accepted" }>((r) => (answer = r)));
    const root = render(NoticeStack, { notices: [notice("a")], send });
    const dismissButton = find(root, "button.dismiss");
    dismissButton.click();
    flushSync();
    expect(dismissButton.getAttribute("aria-disabled")).toBe("true");
    expect(dismissButton.hasAttribute("disabled")).toBe(false);
    dismissButton.click();
    expect(send).toHaveBeenCalledTimes(1);
    answer({ status: "accepted" });
    await Promise.resolve();
    await Promise.resolve();
    flushSync();
    expect(dismissButton.getAttribute("aria-disabled")).not.toBe("true");
  });

  it("shows the core's refusal on the notice", async () => {
    const send = vi.fn(async () => ({ status: "rejected", error: { code: "unavailable", command: "tool.run" } }) as const);
    const root = render(NoticeStack, { notices: [reminder], send, actions: true });
    find(root, ".actions button").click();
    await Promise.resolve();
    await Promise.resolve();
    flushSync();
    expect(find(root, ".refused").textContent).toBe("Jarvis n'a pas pu le faire. Réessaie dans un instant.");
  });
});

describe("the update's notice", () => {
  const ready: UpdateState = { phase: "ready", version: "0.2.0", notes: "", sizeBytes: null };

  /** A kept closed version, `closed` at first. */
  function closedAt(closed: string | null): ClosedVersion & { kept: string | null } {
    const memory = {
      kept: closed,
      read: () => memory.kept,
      write: (version: string) => void (memory.kept = version),
    };
    return memory;
  }

  it("brings its card into sight, then the newest message's", () => {
    const seen: (string | undefined)[] = [];
    const scroll = vi.spyOn(HTMLElement.prototype, "scrollIntoView").mockImplementation(function (this: HTMLElement) {
      seen.push(this.querySelector(".text")?.textContent ?? undefined);
    });
    const { send } = fakeSend();
    render(NoticeStack, { notices: [notice("a"), notice("b")], send, actions: true, update: ready, closedUpdate: closedAt(null) });
    flushSync();
    expect(seen.slice(0, 2)).toEqual(["Version 0.2.0 prête", "texte b"]);
    scroll.mockRestore();
  });

  it("keeps the newest message beside it where there is room for one", () => {
    const { send } = fakeSend();
    const notices = [notice("a"), notice("b")];
    const root = render(NoticeStack, { notices, send, actions: true, update: ready, closedUpdate: closedAt(null), room: 1 });
    expect([...root.querySelectorAll(".notice:not(.update) .text")].map((p) => p.textContent)).toEqual(["texte b"]);
    expect(root.querySelector(".update")).not.toBeNull();
  });

  it("names the version and installs on a click only", async () => {
    const { send, sent } = fakeSend();
    const root = render(NoticeStack, { notices: [], send, actions: true, update: ready, closedUpdate: closedAt(null) });
    expect(find(root, ".update .text").textContent).toBe("Version 0.2.0 prête");
    expect(sent).toEqual([]);
    find(root, ".update .actions button").click();
    await Promise.resolve();
    expect(sent).toEqual([{ type: "update.install" }]);
  });

  it("comes first and takes one of the three places", () => {
    const { send } = fakeSend();
    const root = render(NoticeStack, {
      notices: ["a", "b", "c"].map((id) => notice(id)),
      send,
      actions: true,
      update: ready,
      closedUpdate: closedAt(null),
    });
    expect([...root.querySelectorAll(".notice .text")].map((p) => p.textContent)).toEqual([
      "Version 0.2.0 prête",
      "texte c",
      "texte b",
    ]);
    expect(find(root, ".more").textContent).toBe("1 autre message");
  });

  it("closes once for its version, without a command, and comes back for the next", () => {
    const { send, sent } = fakeSend();
    const closed = closedAt(null);
    const root = render(NoticeStack, { notices: [], send, actions: true, update: ready, closedUpdate: closed });
    find(root, 'button[aria-label="Fermer : Version 0.2.0 prête"]').click();
    flushSync();
    expect(root.querySelector(".update")).toBeNull();
    expect(closed.kept).toBe("0.2.0");
    expect(sent).toEqual([]);

    const next = render(NoticeStack, {
      notices: [],
      send,
      actions: true,
      update: { ...ready, version: "0.3.0" },
      closedUpdate: closed,
    });
    expect(find(next, ".update .text").textContent).toBe("Version 0.3.0 prête");
  });

  it("stays closed at the next start for the version closed", () => {
    const { send } = fakeSend();
    const root = render(NoticeStack, { notices: [], send, actions: true, update: ready, closedUpdate: closedAt("0.2.0") });
    expect(root.querySelector(".update")).toBeNull();
  });

  it("is not shown by the orb, which may not install, nor before the download ends", () => {
    const { send } = fakeSend();
    const orb = render(NoticeStack, { notices: [], send, update: ready, closedUpdate: closedAt(null) });
    expect(orb.querySelector(".update")).toBeNull();
    const downloading = render(NoticeStack, {
      notices: [],
      send,
      actions: true,
      update: { phase: "downloading", version: "0.2.0", doneBytes: 1, totalBytes: 2 },
      closedUpdate: closedAt(null),
    });
    expect(downloading.querySelector(".update")).toBeNull();
  });

  it("shows why the core did not install", async () => {
    const send = vi.fn(
      async () => ({ status: "rejected", error: { code: "unavailable", command: "update.install" } }) as const,
    );
    const root = render(NoticeStack, { notices: [], send, actions: true, update: ready, closedUpdate: closedAt(null) });
    find(root, ".update .actions button").click();
    await Promise.resolve();
    await Promise.resolve();
    flushSync();
    expect(find(root, ".update .refused").textContent).toBe("Le service de mise à jour ne répond pas.");
  });
});
