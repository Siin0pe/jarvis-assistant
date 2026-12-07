// @vitest-environment happy-dom
// A link outside Jarvis (JAR-161): in the app the webview never follows it
// and the system's browser opens it; in a browser it opens as usual. And
// the shell's capability lets the opener open http(s) only.
import { describe, expect, it, vi } from "vitest";
import capability from "../../../src-tauri/capabilities/default.json";
import { externalClick } from "./external";

const click = (button = 0) => new MouseEvent(button === 0 ? "click" : "auxclick", { button, cancelable: true });

describe("externalClick", () => {
  it("hands the address to the system's browser in the app, and stops the webview", async () => {
    const open = vi.fn(async () => {});
    const event = click();
    externalClick("https://brave.com/", open, () => true)(event);
    expect(event.defaultPrevented).toBe(true);
    expect(open).toHaveBeenCalledWith("https://brave.com/");
  });

  it("opens on the middle button too, never on the right one or back and forward", () => {
    const open = vi.fn(async () => {});
    const handler = externalClick("https://brave.com/", open, () => true);
    handler(click(1));
    expect(open).toHaveBeenCalledTimes(1);
    for (const button of [2, 3, 4]) {
      const event = click(button);
      handler(event);
      expect(event.defaultPrevented).toBe(false);
    }
    expect(open).toHaveBeenCalledTimes(1);
  });

  it("leaves the link to the browser outside the app", () => {
    const open = vi.fn(async () => {});
    const event = click();
    externalClick("https://brave.com/", open, () => false)(event);
    expect(event.defaultPrevented).toBe(false);
    expect(open).not.toHaveBeenCalled();
  });

  it("warns without the address when the shell refuses it", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    externalClick("https://secret.example/token", async () => Promise.reject(new Error("forbidden")), () => true)(click());
    await vi.waitFor(() => expect(warn).toHaveBeenCalled());
    expect(JSON.stringify(warn.mock.calls)).not.toContain("secret.example");
    warn.mockRestore();
  });
});

describe("the main window's capability", () => {
  it("lets the opener open http and https addresses only, never this machine's", () => {
    const opener = capability.permissions.filter((p) => JSON.stringify(p).includes("opener:"));
    expect(opener).toHaveLength(1);
    const [permission] = opener as { identifier: string; allow: { url: string }[]; deny: { url: string }[] }[];
    expect(permission.identifier).toBe("opener:allow-open-url");
    expect(permission.allow).toEqual([{ url: "https://*" }, { url: "http://*" }]);
    const denied = permission.deny.map((entry) => entry.url);
    for (const host of ["localhost", "127.", "[[]::1]", "tauri.localhost"]) {
      for (const scheme of ["http", "https"]) expect(denied).toContain(`${scheme}://${host}*`);
    }
  });
});
