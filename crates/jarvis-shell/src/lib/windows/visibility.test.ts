import { describe, expect, it } from "vitest";

import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import { Visibility, type Page } from "./visibility.svelte";

/** A page whose visibility the test sets. */
class FakePage implements Page {
  visibilityState: DocumentVisibilityState = "visible";
  attributes = new Set<string>();
  documentElement = {
    toggleAttribute: (name: string, on: boolean) => {
      if (on) this.attributes.add(name);
      else this.attributes.delete(name);
      return on;
    },
  } as HTMLElement;
  #listeners = new Set<() => void>();
  addEventListener(_type: "visibilitychange", listener: () => void): void {
    this.#listeners.add(listener);
  }
  removeEventListener(_type: "visibilitychange", listener: () => void): void {
    this.#listeners.delete(listener);
  }
  set(state: DocumentVisibilityState): void {
    this.visibilityState = state;
    for (const listener of this.#listeners) listener();
  }
}

function recorder(): { sent: Command[]; send: (c: Command) => Promise<CommandOutcome> } {
  const sent: Command[] = [];
  return { sent, send: async (c) => (sent.push(c), { status: "accepted" }) };
}

describe("Visibility", () => {
  it("sends the first reading and each change to the core", () => {
    const page = new FakePage();
    const { sent, send } = recorder();
    const stop = new Visibility(page, send).start();
    page.set("hidden");
    page.set("visible");
    expect(sent).toEqual([
      { type: "hud.visibility", visible: true },
      { type: "hud.visibility", visible: false },
      { type: "hud.visibility", visible: true },
    ]);
    stop();
    page.set("hidden");
    expect(sent).toHaveLength(3);
  });

  it("says it again when asked, once the windows have moved", () => {
    const page = new FakePage();
    const { sent, send } = recorder();
    const visibility = new Visibility(page, send);
    visibility.start();
    visibility.report();
    expect(sent).toEqual([
      { type: "hud.visibility", visible: true },
      { type: "hud.visibility", visible: true },
    ]);
  });

  it("marks a hidden page so its animations pause", () => {
    const page = new FakePage();
    page.visibilityState = "hidden";
    const visibility = new Visibility(page, null);
    visibility.start();
    expect(visibility.visible).toBe(false);
    expect(page.attributes.has("data-hidden")).toBe(true);
    page.set("visible");
    expect(visibility.visible).toBe(true);
    expect(page.attributes.has("data-hidden")).toBe(false);
  });
});
