// @vitest-environment happy-dom
// The notices by the orb and on the full screen: what they show, what they
// send, and that nothing takes the focus.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Command } from "../protocol/Command";
import type { Notice } from "../protocol/Notice";
import { find, render } from "../ui/test/mount";
import NoticeStack from "./NoticeStack.svelte";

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
    expect(region.getAttribute("aria-label")).toBe("Notices de Jarvis");
  });

  it("names a warning and an error in words, not by color alone, and no other level", () => {
    const root = render(NoticeStack, {
      notices: [
        notice("i", { level: "info" }),
        notice("s", { level: "success" }),
        notice("w", { level: "warning" }),
        notice("e", { level: "error" }),
      ],
    });
    expect([...root.querySelectorAll(".level")].map((p) => p.textContent)).toEqual(["Attention", "Erreur"]);
  });

  it("folds the oldest shown and counts the ones past three", () => {
    const root = render(NoticeStack, { notices: ["a", "b", "c", "d"].map((id) => notice(id)) });
    expect(find(root, ".more").textContent).toBe("1 autre notice");
    expect(find(root, ".folded .unfold").textContent?.trim()).toBe("texte b");
    expect([...root.querySelectorAll(".text")].map((p) => p.textContent)).toEqual(["texte c", "texte d"]);
  });

  it("unfolds the oldest on a click", () => {
    const root = render(NoticeStack, { notices: [notice("a"), notice("b")] });
    find(root, ".unfold").click();
    flushSync();
    expect(root.querySelector(".folded")).toBeNull();
    expect(root.querySelectorAll(".text")).toHaveLength(2);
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
    // disabled as it is pressed throws its focus to `<body>` (JAR-162).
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
