// « Quitter Jarvis » from the orb (JAR-188): Tauri's core exit, granted to
// the orb's window alone.
import { describe, expect, it, vi } from "vitest";

import mainCapability from "../../../src-tauri/capabilities/default.json";
import orbCapability from "../../../src-tauri/capabilities/orb.json";
import { quit } from "./quit";

const exit = vi.hoisted(() => vi.fn(async (_code: number) => {}));
vi.mock("@tauri-apps/api/app", () => ({ exit }));

describe("quit", () => {
  it("ends the application with code 0, as the tray icon's item does", async () => {
    await quit();
    expect(exit).toHaveBeenCalledExactlyOnceWith(0);
  });

  it("is granted to the orb's window, which gets no other app or menu permission", () => {
    const sensitive = (permission: string) => /^core:(app|menu|default)/.test(permission);
    expect(orbCapability.permissions.filter(sensitive)).toEqual(["core:app:allow-exit"]);
    expect(mainCapability.permissions).not.toContain("core:app:allow-exit");
  });
});
