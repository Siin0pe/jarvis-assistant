// @vitest-environment happy-dom
// With less motion asked (ENF-07), the central core stands still and says
// why, or the user takes it for a hang (JAR-180). Svelte reads
// `prefers-reduced-motion` once, when `svelte/motion` loads: the media query
// is stubbed before any import, its answer read at each mount.
import { describe, expect, it, vi } from "vitest";

const motion = vi.hoisted(() => {
  const state = { reduced: false };
  const real = window.matchMedia.bind(window);
  window.matchMedia = (query: string) => {
    if (!query.includes("prefers-reduced-motion")) return real(query);
    const list = real(query);
    return Object.defineProperty(list, "matches", { get: () => state.reduced });
  };
  return state;
});

import { HudStore } from "../../stores/hud.svelte";
import { settings } from "../../stores/test/settings";
import { coreTexts } from "../../texts";
import { render } from "../../ui/test/mount";
import CentralCore from "./CentralCore.svelte";

describe("CentralCore with less motion", () => {
  it("says it is still on purpose when the system asks for less motion", () => {
    motion.reduced = true;
    const root = render(CentralCore, { store: new HudStore({ now: () => 0 }) });
    expect(root.textContent).toContain(coreTexts.stillMotion);
  });

  it("says nothing of motion when it moves", () => {
    motion.reduced = false;
    const root = render(CentralCore, { store: new HudStore({ now: () => 0 }) });
    expect(root.textContent).not.toContain(coreTexts.stillMotion);
  });

  it("says it is still when the core's setting asks for less motion (JAR-246)", () => {
    motion.reduced = false;
    const store = new HudStore({ now: () => 0 });
    store.state.settings = settings({ reducedMotion: true });
    const root = render(CentralCore, { store });
    expect(root.textContent).toContain(coreTexts.stillMotion);
  });
});
