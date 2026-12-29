// @vitest-environment happy-dom
// The plugin popups (ADR-0067): each surface of the protocol drawn
// from the stream the core publishes, its privacy sentence from the HUD's
// text module, its buttons sent as `tool.run`, and its close as
// `popup.close`. The fixtures are the ones `jarvis-protocol` writes.
import { flushSync } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Clock } from "../clock";
import { loadFixture } from "../demo/fixtures";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { HudState } from "../stores/hud";
import { apply, initialState } from "../stores/hud";
import { liveProps } from "../fullscreen/answer/test/live.svelte";
import { find, render } from "../ui/test/mount";
import Popups from "./Popups.svelte";

/** A clock stopped after the fixtures' events (their first one is at 10.3 s). */
class FixedClock implements Clock {
  constructor(public at = 20_000) {}
  now(): number {
    return this.at;
  }
}

function fakeSend() {
  const sent: Command[] = [];
  const send = async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    return { status: "accepted" };
  };
  return { send, sent };
}

/** The state after the fixture's `popup.shown`, before its close. */
async function shown(name: string): Promise<HudState> {
  const events = await loadFixture(name);
  if (events === null) throw new Error(`no fixture ${name}`);
  const state = initialState();
  const [first] = events;
  if (first === undefined) throw new Error(`empty fixture ${name}`);
  apply(state, first);
  return state;
}

interface PopupOptions {
  clock?: Clock;
  calendar?: Clock;
  send?: ReturnType<typeof fakeSend>["send"];
  reducedMotion?: boolean;
}

function popup(state: HudState, props: PopupOptions = {}) {
  const fake = fakeSend();
  return {
    sent: fake.sent,
    root: render(Popups, {
      popups: state.popups,
      clock: props.clock ?? new FixedClock(),
      send: props.send ?? fake.send,
      calendar: props.calendar,
      reducedMotion: props.reducedMotion ?? false,
    }),
  };
}

function button(root: HTMLElement, label: string): HTMLButtonElement {
  const found = [...root.querySelectorAll("button")].find((b) => b.textContent?.trim() === label);
  if (!found) throw new Error(`no button ${label}`);
  return found;
}

/**
 * The popup of `state` on a clock that runs, `ms` after it was shown; with
 * `changedAtMs`, the calendar starts then and runs too.
 */
function after(
  state: HudState,
  ms: number,
  { changedAtMs, reducedMotion }: { changedAtMs?: number; reducedMotion?: boolean } = {},
): HTMLElement {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "requestAnimationFrame", "cancelAnimationFrame", "performance"] });
  const shownAtMs = state.popups[0]?.shownAtMs ?? 0;
  const startedAt = performance.now();
  const elapsed = () => performance.now() - startedAt;
  const root = popup(state, {
    clock: { now: () => shownAtMs + elapsed() },
    calendar: changedAtMs === undefined ? undefined : { now: () => changedAtMs + elapsed() },
    reducedMotion,
  }).root;
  advance(ms);
  return root;
}

function advance(ms: number): void {
  vi.advanceTimersByTime(ms);
  flushSync();
}

describe("Popups", () => {
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it("keeps drawing after its frame's entry until every source is in", async () => {
    const rows = [...after(await shown("popup_sources"), 5_000).querySelectorAll("li")];
    expect(rows.length).toBeGreaterThan(0);
    expect(rows.map((li) => [li.getAttribute("style") ?? "", li.inert])).toEqual(rows.map(() => ["", false]));
  });

  it("keeps drawing until every line of a changed file is in", async () => {
    const lines = [...after(await shown("popup_file_change"), 5_000).querySelectorAll<HTMLElement>(".line")];
    expect(lines.map((line) => line.style.opacity)).toEqual(["1", "1", "1", "1"]);
  });

  it("keeps drawing until every Office change is listed", async () => {
    const rows = [...after(await shown("popup_office_changes"), 5_000).querySelectorAll("li")];
    expect(rows.map((li) => li.style.opacity)).toEqual(["1", "1"]);
  });

  it("keeps the dashes around the looked-at area moving", async () => {
    const area = find(after(await shown("popup_screen_look"), 2_000), ".selection");
    const before = area.getAttribute("style");
    advance(300);
    expect(area.getAttribute("style")).not.toBe(before);
  });

  it("draws no frame for a look at the screen with reduced motion", async () => {
    const frames = vi.fn();
    vi.stubGlobal("requestAnimationFrame", frames);
    const area = find(popup(await shown("popup_screen_look"), { reducedMotion: true }).root, ".selection");
    expect(area.getAttribute("style")).toContain("left: 112px");
    expect(frames).not.toHaveBeenCalled();
  });

  it("stops drawing frames when reduced motion is asked for with a look at the screen open", async () => {
    vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame"] });
    const state = await shown("popup_screen_look");
    const props = liveProps({ popups: state.popups, clock: new FixedClock(), send: fakeSend().send, reducedMotion: false });
    render(Popups, props);
    advance(100);
    expect(vi.getTimerCount()).toBe(1);
    props.reducedMotion = true;
    flushSync();
    advance(100);
    expect(vi.getTimerCount()).toBe(0);
  });

  it.each([false, true])("says how long ago a file changed as time passes, reduced motion %s", async (reducedMotion) => {
    const state = await shown("popup_file_change");
    const surface = state.popups[0]?.surface;
    if (surface?.kind !== "file_change") throw new Error("no file change in the fixture");
    const root = after(state, 5_000, { changedAtMs: surface.changedAtMs, reducedMotion });
    expect(find(root, ".subtitle").textContent).toContain("il y a quelques secondes");
    advance(56_000);
    expect(find(root, ".subtitle").textContent).toContain("il y a une minute");
    advance(60_000);
    expect(find(root, ".subtitle").textContent).toContain("il y a 2 minutes");
  });

  it("draws a web search: its answer and its sources", async () => {
    const root = popup(await shown("popup_sources")).root;
    expect(find(root, "h2").textContent).toBe("Quels serveurs MCP de recherche web gratuits peut-on brancher ?");
    expect(root.textContent).toContain("L'API de Brave a une offre gratuite");
    expect(root.textContent).toContain("Brave Search API, offres et quotas");
    expect(root.querySelector(".privacy")).toBeNull();
  });

  it("draws a look at the screen: the area, the question and the answer", async () => {
    const root = popup(await shown("popup_screen_look")).root;
    const area = find(root, ".selection").getAttribute("style") ?? "";
    expect(area).toContain("left: 112px");
    expect(area).toContain("width: 728px");
    expect(find(root, "h2").textContent).toBe("Qu'est-ce qui cloche sur ce graphique ?");
    expect(find(root, ".answer").textContent).toContain("La dernière barre chute nettement");
    expect(root.querySelector(".privacy")).toBeNull();
  });

  it("draws a changed file and runs its undo and open actions as tools", async () => {
    const { root, sent } = popup(await shown("popup_file_change"));
    expect(find(root, "h2").textContent).toBe("Jarvis a modifié jest.config.js");
    expect(root.querySelectorAll(".line")).toHaveLength(4);
    button(root, "Annuler la modification").click();
    button(root, "Ouvrir le fichier").click();
    expect(sent).toEqual([
      {
        type: "tool.run",
        pluginId: "jarvis.files",
        tool: "files.undo",
        arguments: { path: "/home/camille/projets/api/jest.config.js" },
        label: "Annuler la modification",
      },
      {
        type: "tool.run",
        pluginId: "jarvis.files",
        tool: "files.open",
        arguments: { path: "/home/camille/projets/api/jest.config.js" },
        label: "Ouvrir le fichier",
      },
    ]);
  });

  it("says that a changed file was put back, and where it is", async () => {
    const events = await loadFixture("popup_file_change");
    const [first] = events ?? [];
    if (first?.event.type !== "popup.shown" || first.event.surface.kind !== "file_change") {
      throw new Error("no file change in the fixture");
    }
    const state = initialState();
    apply(state, { ...first, event: { ...first.event, surface: { ...first.event.surface, status: "undone" } } });
    const root = popup(state).root;
    expect(find(root, ".undone").textContent).toBe("Modification annulée.");
    expect(find(root, ".subtitle").textContent).toContain("Dans ~/projets/api, ");
  });

  it("draws the Office changes, the slide's render and its check, and opens the document", async () => {
    const { root, sent } = popup(await shown("popup_office_changes"));
    expect(root.textContent).toContain("2 modifications dans Revue T4.pptx");
    expect(root.textContent).toContain("Diapositive 4 ajoutée");
    const image = find<HTMLImageElement>(root, "img");
    expect(image.getAttribute("alt")).toContain("Diapositive avec un titre");
    expect(image.getAttribute("src")).toMatch(/^data:image\/png;base64,/);
    expect(root.textContent).toContain("aucun texte qui déborde");
    button(root, "Voir dans PowerPoint").click();
    expect(sent).toEqual([
      {
        type: "tool.run",
        pluginId: "jarvis.office",
        tool: "pptx.open",
        arguments: { document: "Revue T4.pptx" },
        label: "Voir dans PowerPoint",
      },
    ]);
  });

  it("asks the core to close the popup on its button, once", async () => {
    const { root, sent } = popup(await shown("popup_file_change"));
    find(root, "button.close").click();
    find(root, "button.close").click();
    expect(sent).toEqual([{ type: "popup.close", popupId: "popup-file" }]);
  });

  it("closes on Escape too", async () => {
    const { root, sent } = popup(await shown("popup_file_change"));
    const escape = new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
    find(root, "h2").dispatchEvent(escape);
    expect(escape.defaultPrevented).toBe(true);
    expect(sent).toEqual([{ type: "popup.close", popupId: "popup-file" }]);
  });

  it("shows nothing once the core closed the popup", async () => {
    const state = await shown("popup_file_change");
    const events = await loadFixture("popup_file_change");
    const closed = events?.[1];
    if (closed === undefined) throw new Error("no close in the fixture");
    apply(state, closed);
    const root = popup(state).root;
    expect(root.querySelector("dialog")).toBeNull();
  });
});
