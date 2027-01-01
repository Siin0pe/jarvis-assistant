// @vitest-environment happy-dom
// The full screen's corner actions: the settings and the history open from
// the header, and the help's « Réduire en orbe » does what Escape does (tested
// in `MainWindow.test.ts`). A fresh
// store reads the recorded settings and the registered shortcuts from its
// first snapshot.
import { flushSync, mount, unmount } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import { Navigator } from "../nav/navigator.svelte";
import { DEFAULT_SECTION } from "../nav/screen";
import { CLOSED_KEY } from "../notices/update";
import onboardingFixture from "../protocol/fixtures/outcomes/onboarding.get.json";
import pluginList from "../protocol/fixtures/outcomes/plugin.list.json";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { Event } from "../protocol/Event";
import type { Feed } from "../protocol/Feed";
import type { HomeEntry } from "../protocol/HomeEntry";
import type { OnboardingState } from "../protocol/OnboardingState";
import { HudStore } from "../stores/hud.svelte";
import type { Snapshot } from "../stores/source";
import { settings } from "../stores/test/settings";
import { texts } from "../texts";
import { find, render } from "../ui/test/mount";
import Fullscreen from "./Fullscreen.svelte";

/** A core with no service for `plugin.list`: it says `unavailable`. */
const noPlugins = async (): Promise<CommandOutcome> => ({
  status: "rejected",
  error: { code: "unavailable", command: "plugin.list" },
});

/** The feed fixture `cargo test` writes from `jarvis-protocol` (`mock::feed`). */
const feeds = import.meta.glob<Feed>("../protocol/fixtures/feed/*.json", { import: "default", eager: true });

function navigator(): Navigator {
  return new Navigator({ reduce: vi.fn(async () => {}), restore: vi.fn(async () => {}), reduced: async () => false });
}

/**
 * The snapshot a fresh HUD opens with: the settings recorded as the user left
 * them (no telemetry, English) and the shortcuts the shell registered.
 */
function startSnapshot(): Snapshot {
  const feed = feeds["../protocol/fixtures/feed/snapshot_mid_turn.json"];
  if (feed?.kind !== "snapshot") throw new Error("no snapshot fixture");
  return {
    ...feed,
    missed: 0,
    seq: 0,
    tsMs: 0,
    session: null,
    status: {
      ...feed.status,
      activeTurn: null,
      sessionId: null,
      settings: { ...feed.status.settings, showTelemetry: false, language: "en" },
      shortcuts: [
        { action: "wake", keys: "Control+Space", state: "active" },
        { action: "pause", keys: "Control+Shift+KeyP", state: "active" },
        { action: "stop", keys: "Control+Shift+KeyS", state: "active" },
      ],
    },
  };
}

function fullscreen() {
  const windows = { reduce: vi.fn(async () => {}), restore: vi.fn(async () => {}), reduced: async () => false };
  const nav = new Navigator(windows);
  const sent: Command[] = [];
  const send = vi.fn<Send>(async (command) => {
    sent.push(command);
    return noPlugins();
  });
  const root = render(Fullscreen, { nav, send });
  // The screen reads the plugin list when it mounts; only the keys matter.
  sent.length = 0;
  return { nav, root, sent, windows };
}

/** A key press on the window, as a browser sends it. */
function press(event: "keydown" | "keyup", init: KeyboardEventInit = {}, target: EventTarget = document.body) {
  target.dispatchEvent(new KeyboardEvent(event, { key: " ", bubbles: true, cancelable: true, ...init }));
}

describe("the full screen's corner actions", () => {
  it("opens the settings and the history", () => {
    const { nav, root } = fullscreen();
    find(root, 'button[aria-label="Réglages"]').click();
    expect(nav.screen).toEqual({ name: "settings", section: DEFAULT_SECTION });
    find(root, 'button[aria-label="Historique"]').click();
    expect(nav.screen).toEqual({ name: "history" });
  });

  it("reduces to the orb, and stays on the full screen for the way back", () => {
    const { nav, root, windows } = fullscreen();
    find<HTMLButtonElement>(root, 'button[aria-label="Aide"]').click();
    const line = [...root.querySelectorAll<HTMLButtonElement>(".help dd button")].find(
      (b) => b.textContent === texts.keys.reduce.action,
    );
    expect(line?.type).toBe("button");
    line!.click();
    expect(windows.reduce).toHaveBeenCalledOnce();
    expect(windows.restore).not.toHaveBeenCalled();
    expect(nav.screen).toEqual({ name: "fullscreen" });
  });

  it("sets the top right column in when the bar of functions is on the right", () => {
    const margin = (functionBar: "left" | "right") => {
      const store = new HudStore({ now: () => 0 });
      const snapshot = startSnapshot();
      store.reload({ ...snapshot, status: { ...snapshot.status, settings: { ...snapshot.status.settings, functionBar } } });
      const root = render(Fullscreen, { nav: navigator(), store, send: async () => noPlugins() });
      return find<HTMLElement>(root, "header .end").style.marginRight;
    };
    expect(margin("left")).toBe("");
    expect(margin("right")).toMatch(/^[\d.]+px$/);
  });
});

describe("a downloaded update", () => {
  /** The full screen on a store whose update is `ready`, version 0.2.0. */
  function waiting(): { nav: Navigator; root: HTMLElement } {
    const store = new HudStore({ now: () => 0 });
    const snapshot = startSnapshot();
    store.reload({
      ...snapshot,
      status: { ...snapshot.status, update: { phase: "ready", version: "0.2.0", notes: "", sizeBytes: null } },
    });
    const nav = navigator();
    const root = render(Fullscreen, { nav, store, send: async () => noPlugins() });
    return { nav, root };
  }

  it("marks the gear, which opens « Mises à jour »", () => {
    const { nav, root } = waiting();
    const gear = find(root, 'button[aria-label="Réglages · mise à jour prête"]');
    expect(gear.querySelector(".mark")).not.toBeNull();
    gear.click();
    expect(nav.screen).toEqual({ name: "settings", section: "updates" });
  });

  it("shows its notice by the core's", () => {
    const { root } = waiting();
    expect(find(root, ".notice.update .text").textContent).toBe("Version 0.2.0 prête");
  });

  it("keeps the gear's mark once its notice is closed", () => {
    try {
      localStorage.removeItem(CLOSED_KEY);
      const { root } = waiting();
      find<HTMLButtonElement>(root, 'button[aria-label="Fermer : Version 0.2.0 prête"]').click();
      flushSync();
      expect(root.querySelector(".notice.update")).toBeNull();
      expect(root.querySelector('button[aria-label="Réglages · mise à jour prête"] .mark')).not.toBeNull();
    } finally {
      localStorage.removeItem(CLOSED_KEY);
    }
  });

  it("leaves the gear plain and its page the default one while none waits", () => {
    const { root } = fullscreen();
    expect(root.querySelector(".mark")).toBeNull();
  });
});

describe("a fresh start", () => {
  it("reads the recorded settings and shortcuts from the first snapshot", () => {
    const store = new HudStore({ now: () => 0 });
    store.reload(startSnapshot());
    const root = render(Fullscreen, {
      nav: navigator(),
      store,
      send: async () => noPlugins(),
      wallClock: { now: () => new Date(2026, 11, 1, 9, 42).getTime() },
    });

    // `showTelemetry` is false in `config.toml`: the footer must not show it.
    expect(root.querySelector('dl[aria-label="Mesures"]')).toBeNull();
    // The language is English, not the HUD's French default.
    expect(find(root, "time .date").textContent).toContain("December");
    // The help names the shortcuts the shell registered, not an empty list.
    find(root, 'button[aria-label="Aide"]').click();
    flushSync();
    expect(root.textContent).toContain("Ctrl+Espace M'appeler");
  });
});

describe("the footer's processor", () => {
  it("is named over its load as the core read it, without its trademark signs", () => {
    const store = new HudStore({ now: () => 0 });
    const snapshot = startSnapshot();
    const settings = { ...snapshot.status.settings, showTelemetry: true };
    const onboarding = { ...onboardingFixture.onboarding, open: false } as OnboardingState;
    store.reload({ ...snapshot, status: { ...snapshot.status, settings, onboarding } });
    const root = render(Fullscreen, { nav: navigator(), store, send: async () => noPlugins() });
    expect(find(root, ".cpu .tooltip").textContent).toBe("AMD Ryzen 9 9950X");
  });
});

describe("push to talk with Space", () => {
  it("sends pressed once, then released once", () => {
    const { sent } = fullscreen();
    press("keydown");
    // The key's own repeats do not press again.
    press("keydown", { repeat: true });
    press("keyup");
    expect(sent).toEqual([
      { type: "voice.ptt", pressed: true },
      { type: "voice.ptt", pressed: false },
    ]);
  });

  it("leaves Space to a text field", () => {
    const { root, sent } = fullscreen();
    const field = document.createElement("input");
    root.append(field);
    field.focus();
    press("keydown", {}, field);
    press("keyup", {}, field);
    expect(sent).toEqual([]);
  });

  it("leaves Space to a focused button, and Ctrl+Space to the global shortcut", () => {
    const { root, sent } = fullscreen();
    const control = find<HTMLButtonElement>(root, "button");
    control.focus();
    press("keydown", {}, control);
    press("keyup", {}, control);
    press("keydown", { ctrlKey: true });
    press("keyup", { ctrlKey: true });
    expect(sent).toEqual([]);
  });

  it("releases the key when the window loses the focus", () => {
    const { sent } = fullscreen();
    press("keydown");
    window.dispatchEvent(new Event("blur"));
    press("keyup");
    expect(sent).toEqual([
      { type: "voice.ptt", pressed: true },
      { type: "voice.ptt", pressed: false },
    ]);
  });

  it("releases the key when the screen is left while it is held", async () => {
    const sent: Command[] = [];
    const send: Send = async (command) => {
      sent.push(command);
      return noPlugins();
    };
    const windows = { reduce: vi.fn(async () => {}), restore: vi.fn(async () => {}), reduced: async () => false };
    const screen = mount(Fullscreen, { target: document.body, props: { nav: new Navigator(windows), send } });
    flushSync();
    press("keydown");
    await unmount(screen);
    expect(sent.filter((c) => c.type === "voice.ptt")).toEqual([
      { type: "voice.ptt", pressed: true },
      { type: "voice.ptt", pressed: false },
    ]);
  });

  it("leaves a microphone the user cut alone", () => {
    const store = new HudStore({ now: () => 0 });
    const snapshot = startSnapshot();
    store.reload({ ...snapshot, status: { ...snapshot.status, voiceMode: "muted" } });
    const sent: Command[] = [];
    const root = render(Fullscreen, {
      nav: navigator(),
      store,
      send: async (command) => {
        sent.push(command);
        return noPlugins();
      },
    });
    press("keydown");
    press("keyup");
    expect(sent.filter((c) => c.type === "voice.ptt")).toEqual([]);
    expect(root.textContent).not.toContain("Parler, touche maintenue");

    // Typing still works: a letter lands in the field.
    press("keydown", { key: "b" });
    flushSync();
    expect(find<HTMLInputElement>(root, "footer input").value).toBe("b");
  });

  it("names the key in the help", () => {
    expect(fullscreen().root.textContent).toContain("Parler, touche maintenue");
  });
});

describe("the bottom bar", () => {
  it("keeps one entry button and the two icons while Jarvis's state changes", async () => {
    const store = new HudStore({ now: () => 0 });
    const snapshot = startSnapshot();
    store.reload({ ...snapshot, status: { ...snapshot.status, listen: "idle", speaking: false } });
    const root = render(Fullscreen, { nav: navigator(), store, send: async () => noPlugins() });
    const names = () =>
      [...root.querySelectorAll("footer .entry button, footer .toggles button")].map((b) => b.getAttribute("aria-label"));
    const primary = find(root, "footer button.primary");
    const receive = (seq: number, event: Event) => {
      store.receive({ seq, tsMs: seq, turnId: null, event });
      flushSync();
    };
    const around = (does: string, mic = "Couper le micro") => ["Joindre des fichiers", does, mic, "Couper le son"];

    expect(names()).toEqual(around("Parler"));
    receive(1, { type: "listen.state", state: "active" });
    expect(names()).toEqual(around("Arrêter l'écoute"));
    receive(2, { type: "speech.state", speaking: true });
    expect(names()).toEqual(around("Arrêter"));
    receive(3, { type: "speech.state", speaking: false });
    receive(4, { type: "listen.state", state: "idle" });
    receive(5, { type: "voice.health", health: { state: "no_device" } });
    expect(names()).toEqual(around("Aucun micro", "Aucun micro"));
    receive(6, { type: "voice.health", health: { state: "ready" } });
    receive(7, { type: "voice.mode", mode: "ptt" });
    expect(names()).toEqual(around("Maintenir pour parler"));
    expect(find(root, "footer button.primary")).toBe(primary);
  });

  it("talks with Space from the empty field, and writes it once something is", () => {
    const store = new HudStore({ now: () => 0 });
    store.reload(startSnapshot());
    const sent: Command[] = [];
    const root = render(Fullscreen, {
      nav: navigator(),
      store,
      send: async (command) => {
        sent.push(command);
        return noPlugins();
      },
    });
    const field = find<HTMLInputElement>(root, "footer input");
    const space = new KeyboardEvent("keydown", { key: " ", bubbles: true, cancelable: true });
    field.dispatchEvent(space);
    press("keyup", {}, field);
    expect(space.defaultPrevented).toBe(true);
    field.value = "a";
    press("keydown", {}, field);
    expect(sent.filter((command) => command.type === "voice.ptt")).toEqual([
      { type: "voice.ptt", pressed: true },
      { type: "voice.ptt", pressed: false },
    ]);
  });
});

describe("the request spoken live", () => {
  it("shows the partial text only while Jarvis listens", () => {
    const store = new HudStore({ now: () => 0 });
    const snapshot = startSnapshot();
    store.reload({ ...snapshot, status: { ...snapshot.status, listen: "idle", speaking: false } });
    const root = render(Fullscreen, { nav: navigator(), store, send: async () => noPlugins() });
    const receive = (seq: number, event: Event, turnId: string | null = null) => {
      store.receive({ seq, tsMs: seq, turnId, event });
      flushSync();
    };

    receive(1, { type: "listen.state", state: "active" });
    receive(2, { type: "listen.partial", text: "bonjour" });
    expect(find(root, ".request").textContent).toBe("« bonjour… »");

    receive(3, { type: "turn.started", lang: "fr", input: { source: "voice", text: "bonjour toi", lang: "fr" } }, "t1");
    expect(find(root, ".request").textContent).toBe("« bonjour toi »");

    receive(4, { type: "listen.state", state: "paused" });
    receive(5, { type: "listen.partial", text: "encore" });
    expect(root.querySelector(".partial")).toBeNull();
  });
});

describe("the lines under the clock", () => {
  const NOW = new Date(2026, 11, 1, 9, 42).getTime();
  const at = (day: number, hour: number, minute: number) => new Date(2026, 11, day, hour, minute).getTime();
  const line = (source: string, text: string, untilMs: number | null = null, lead: HomeEntry["lead"] = null): HomeEntry => ({
    source,
    lead,
    text: { en: text, fr: text },
    untilMs,
    open: null,
  });

  /** The full screen at `NOW` with `lines` pushed and `hidden` sources. */
  function shown(lines: HomeEntry[], hidden: string[] = []): HTMLElement {
    const store = new HudStore({ now: () => 0 });
    const recorded = settings();
    store.state.settings = { ...recorded, display: { ...recorded.display, hiddenHomeLines: hidden } };
    const root = render(Fullscreen, { nav: navigator(), store, send: async () => noPlugins(), wallClock: { now: () => NOW } });
    store.receive({ seq: 1, tsMs: 0, turnId: null, event: { type: "home.changed", lines } });
    flushSync();
    return root;
  }

  const textsOf = (root: HTMLElement) =>
    [...root.querySelectorAll("header .home-lines .line")].map((one) => one.textContent?.replace(/\s+/g, " ").trim());

  it("shows one line per source in the order sent, with its marker and text", () => {
    const root = shown([
      line("jarvis.reminders", "Appeler <b>Alex</b>", at(1, 10, 30), { en: "10:30", fr: "10:30" }),
      line("jarvis.weather", "4 °C, nuageux", at(1, 10, 30)),
    ]);
    expect(textsOf(root)).toEqual(["10:30 Appeler <b>Alex</b>", "4 °C, nuageux"]);
    expect(root.querySelector("header .home-lines b")?.textContent).toBe("10:30");
  });

  it("shows nothing for a line past its end or for no line", () => {
    expect(shown([]).querySelector("header .home-lines")).toBeNull();
    expect(shown([line("jarvis.reminders", "Passé", at(1, 9, 41))]).querySelector("header .home-lines")).toBeNull();
  });

  it("hides a source the settings hide", () => {
    const root = shown([line("jarvis.reminders", "Appeler Alex")], ["jarvis.reminders"]);
    expect(root.querySelector("header .home-lines")).toBeNull();
    expect(root.textContent).not.toContain("Appeler Alex");
  });

  it("shows three lines at most", () => {
    const root = shown(["a", "b", "c", "d"].map((id) => line(id, `Ligne ${id}`)));
    expect(textsOf(root)).toEqual(["Ligne a", "Ligne b", "Ligne c"]);
  });
});

describe("after an answer", () => {
  it("opens nothing beside the orb, at rest either", () => {
    const store = new HudStore({ now: () => 12_000 });
    store.reload(startSnapshot());
    const root = render(Fullscreen, { nav: navigator(), store, send: async () => noPlugins() });

    store.receive({ seq: 1, tsMs: 10_000, turnId: "t1", event: { type: "turn.started", lang: "fr", input: { source: "text", text: "Bonjour" } } });
    store.receive({ seq: 2, tsMs: 10_500, turnId: "t1", event: { type: "turn.delta", text: "Salut." } });
    store.receive({
      seq: 3,
      tsMs: 11_000,
      turnId: "t1",
      event: { type: "turn.ended", status: "done", latency: { firstTokenMs: 500, firstWordMs: null, totalMs: 1000 }, error: null },
    });
    store.receive({ seq: 4, tsMs: 11_100, turnId: "t2", event: { type: "turn.started", lang: "fr", input: { source: "text", text: "Merci" } } });
    flushSync();

    // The earlier answer is read in the history only.
    expect(root.textContent).not.toContain("Salut.");
    expect(root.querySelector(".fullscreen > aside")).toBeNull();
  });
});

describe("the minimal view", () => {
  /** The full screen mid turn, on a core that keeps the view and publishes it. */
  function mid(minimalView = false, draft?: string, refused?: CommandOutcome) {
    const store = new HudStore({ now: () => 12_000 });
    const snapshot = startSnapshot();
    // The running turn, which the other cases drop.
    const feed = feeds["../protocol/fixtures/feed/snapshot_mid_turn.json"];
    if (feed?.kind !== "snapshot") throw new Error("no snapshot fixture");
    let held = {
      ...snapshot.status.settings,
      showTelemetry: true,
      display: { ...snapshot.status.settings.display, minimalView },
    };
    const { activeTurn, sessionId } = feed.status;
    store.reload({ ...snapshot, session: feed.session, status: { ...snapshot.status, activeTurn, sessionId, settings: held } });
    let seq = 0;
    const receive = (event: Event, turnId: string | null = feed.status.activeTurn) => {
      store.receive({ seq: ++seq, tsMs: 12_000, turnId, event });
      flushSync();
    };
    const sent: Command[] = [];
    const send: Send = async (command) => {
      sent.push(command);
      if (command.type === "settings.get") return { status: "settings", settings: held };
      if (command.type === "settings.update") {
        if (refused !== undefined) return refused;
        held = { ...command.settings, revision: held.revision + 1 };
        receive({ type: "settings.changed", settings: held }, null);
        return { status: "accepted" };
      }
      return noPlugins();
    };
    const root = render(Fullscreen, { nav: navigator(), store, send, draft });
    return { root, receive, sent };
  }

  const settle = async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
    flushSync();
  };
  const button = (root: HTMLElement, label: string) => root.querySelector<HTMLButtonElement>(`button[aria-label="${label}"]`);
  const ctrlE = (more: KeyboardEventInit = {}) => press("keydown", { key: "e", ctrlKey: true, ...more });
  const { minimalView: MINIMAL, showAll: ALL, settings: SETTINGS } = texts.nav;
  // The view's button keeps its name; its tooltip says what a press does.
  const viewButton = (root: HTMLElement, says: string) => {
    const found = button(root, MINIMAL);
    return found?.querySelector(".tooltip")?.textContent === says ? found : null;
  };

  it("is switched during an answer, the text and the draft kept", async () => {
    const { root } = mid(false, "Et dem");
    expect(root.querySelector('dl[aria-label="Mesures"]')).not.toBeNull();
    const answer = find(root, ".bottom");
    const field = find<HTMLInputElement>(root, ".entry input");
    expect(answer.textContent?.replace(/\s+/g, " ")).toContain("Lyon");

    ctrlE();
    await settle();
    expect(button(root, SETTINGS)).toBeNull();
    expect(root.querySelector("header time")).toBeNull();
    expect(root.querySelector('dl[aria-label="Mesures"]')).toBeNull();
    expect(find(root, ".side").hidden).toBe(true);
    // The same elements: nothing was mounted again.
    expect(find(root, ".bottom")).toBe(answer);
    expect(answer.textContent?.replace(/\s+/g, " ")).toContain("Lyon");
    expect(find<HTMLInputElement>(root, ".entry input")).toBe(field);
    expect(field.value).toBe("Et dem");

    viewButton(root, ALL)!.click();
    await settle();
    expect(button(root, SETTINGS)).not.toBeNull();
    expect(find(root, ".side").hidden).toBe(false);
    expect(field.value).toBe("Et dem");
  });

  it("leaves the focus where it was when its button is clicked", () => {
    const { root } = mid(true);
    const down = new MouseEvent("mousedown", { bubbles: true, cancelable: true });
    button(root, MINIMAL)!.dispatchEvent(down);
    expect(down.defaultPrevented).toBe(true);
  });

  it("gives the heading the focus that a hidden control held", async () => {
    const { root } = mid();
    button(root, SETTINGS)!.focus();
    ctrlE();
    await settle();
    expect(document.activeElement).toBe(find(root, "h1"));
  });

  it("gives the first action the focus « Tout afficher » held", async () => {
    const { root } = mid(true);
    button(root, MINIMAL)!.focus();
    button(root, MINIMAL)!.click();
    await settle();
    expect(document.activeElement).toBe(button(root, SETTINGS));
  });

  it("is switched by Ctrl+E, once per press, at the revision read last", async () => {
    const { root, sent } = mid();
    ctrlE();
    await settle();
    // Once the first is taken: a change on its way would ignore it anyway.
    ctrlE({ repeat: true });
    await settle();
    expect(viewButton(root, ALL)).not.toBeNull();
    ctrlE();
    await settle();
    expect(button(root, MINIMAL)).toBeNull();
    expect(button(root, SETTINGS)).not.toBeNull();
    const updates = sent.filter((command) => command.type === "settings.update") as Extract<Command, { type: "settings.update" }>[];
    expect(updates.map((command) => command.settings.display.minimalView)).toEqual([true, false]);
    expect(updates.map((command) => command.settings.revision)).toEqual([4, 5]);
  });

  it("drops a refusal once the view changed otherwise", async () => {
    const conflict: CommandOutcome = { status: "rejected", error: { code: "conflict", current: 5 } };
    const { root, receive } = mid(false, undefined, conflict);
    ctrlE();
    await settle();
    expect(root.querySelector("header [role='alert']")).not.toBeNull();
    const held = startSnapshot().status.settings;
    const display = { ...held.display, minimalView: true };
    receive({ type: "settings.changed", settings: { ...held, revision: 6, display } }, null);
    expect(root.querySelector("header [role='alert']")).toBeNull();
  });

  it("is on from the start when the settings recorded it", () => {
    const { root } = mid(true);
    expect(viewButton(root, ALL)).not.toBeNull();
    expect(button(root, SETTINGS)).toBeNull();
    // The turn runs: the line stays, to stop it.
    expect(find(root, ".entry button.primary").getAttribute("aria-label")).toBe(texts.entry.stop);
  });

  it("keeps the card, a message and the model's failure on screen", () => {
    const { root, receive } = mid(true);
    receive({ type: "notice", notice: { id: "n1", pluginId: null, level: "warning", text: "Panne.", spoken: false, actions: [] } }, null);
    receive({ type: "model.health", health: { state: "down", reason: "stopped" } }, null);
    receive({
      type: "permission.request",
      request: { plan: { id: "p1", calls: [], announcement: "", untrustedSources: [] }, always: "never", spokenYes: true, links: null },
    });
    expect(find(root, ".notices").textContent).toContain("Panne.");
    expect(find(root, "header [role='status']").textContent?.trim()).not.toBe("");
    expect(find(root, ".approval").querySelector("button")).not.toBeNull();
    expect(root.querySelector(".approval")?.closest("[hidden]")).toBeNull();
  });

  it("stops an answer but never offers to pause, and shows a cut microphone", () => {
    const { root, receive } = mid(true);
    const entry = () => find(root, ".entry button.primary").getAttribute("aria-label");
    const hiddenEntry = () => find(root, ".entry .composer").classList.contains("hidden");
    expect(entry()).toBe(texts.entry.stop);
    expect(hiddenEntry()).toBe(false);
    expect(find(root, ".toggles .microphone").closest("[hidden]")).not.toBeNull();

    receive({ type: "turn.ended", status: "done", latency: { firstTokenMs: 1, firstWordMs: null, totalMs: 1 }, error: null });
    receive({ type: "speech.state", speaking: false }, null);
    expect(hiddenEntry()).toBe(true);

    receive({ type: "voice.mode", mode: "muted" }, null);
    expect(find(root, ".toggles .microphone").closest("[hidden]")).toBeNull();
  });

  it("says that the microphone is missing or failed", () => {
    const { root, receive } = mid(true);
    const hidden = () => find(root, ".toggles .microphone").closest("[hidden]") !== null;
    for (const health of [{ state: "no_device" }, { state: "failed", reason: "stream" }] as const) {
      receive({ type: "voice.health", health }, null);
      expect(hidden()).toBe(false);
      receive({ type: "voice.health", health: { state: "ready" } }, null);
      expect(hidden()).toBe(true);
    }
  });

  it("keeps Space held when the view changes under it", async () => {
    const { receive, sent } = mid();
    receive({ type: "voice.mode", mode: "ptt" }, null);
    press("keydown");
    ctrlE();
    await settle();
    expect(sent.filter((command) => command.type === "voice.ptt")).toEqual([{ type: "voice.ptt", pressed: true }]);
    press("keyup");
  });
});

describe("the suggestions at rest", () => {
  const PLUGINS = pluginList as unknown as CommandOutcome;
  const PERMISSIONS: CommandOutcome = {
    status: "permission_settings",
    settings: { revision: 0, rules: [], protectedFolders: [], forbiddenFolders: [], folderDeletion: false },
    dataFolder: "C:\\Users\\me\\AppData\\Local\\Jarvis",
  };
  const CONNECTIONS: CommandOutcome = { status: "connections", connections: [] };

  function restStore(language: "fr" | "en" = "fr", minimal = false): HudStore {
    const store = new HudStore({ now: () => 0 });
    const snapshot = startSnapshot();
    const settings = {
      ...snapshot.status.settings,
      language,
      // The answer's words all at once: no frame runs on a stopped clock.
      reducedMotion: true,
      display: { ...snapshot.status.settings.display, minimalView: minimal },
    };
    store.reload({
      ...snapshot,
      status: { ...snapshot.status, listen: "idle", speaking: false, model: { state: "ready" }, settings },
    });
    return store;
  }

  function suggestionsSend(sent: Command[] = []): Send {
    return async (command) => {
      sent.push(command);
      if (command.type === "plugin.list") return PLUGINS;
      if (command.type === "connection.list") return CONNECTIONS;
      if (command.type === "permission.settings") return PERMISSIONS;
      if (command.type === "turn.submit") return { status: "accepted" };
      return noPlugins();
    };
  }

  const buttonNames = (root: HTMLElement) =>
    [...root.querySelectorAll(".suggestions button")].map((b) => b.textContent?.trim());

  it("offers one while a message narrows the request's box", async () => {
    const store = restStore("fr");
    const root = render(Fullscreen, { nav: navigator(), store, send: suggestionsSend() });
    await vi.waitFor(() => expect(buttonNames(root)).toHaveLength(3));
    root.querySelectorAll<HTMLButtonElement>(".suggestions button")[1].focus();
    const message = { id: "n", pluginId: null, level: "info", text: "Un message", spoken: false, actions: [] } as const;
    store.receive({ seq: 1, tsMs: 1, turnId: null, event: { type: "notice", notice: { ...message, actions: [] } } });
    flushSync();
    expect(buttonNames(root)).toEqual(["Cherche les dernières nouvelles"]);
    // The focused one left the row: the title takes the focus.
    await vi.waitFor(() => expect(document.activeElement).toBe(root.querySelector("h1")));
  });

  it("without internet, leaves out what needs it, until it comes back", async () => {
    const store = restStore("fr");
    const root = render(Fullscreen, { nav: navigator(), store, send: suggestionsSend() });
    const line = (source: string): HomeEntry => ({ source, lead: null, text: { en: source, fr: source }, untilMs: null, open: null });
    const lines = () => [...root.querySelectorAll("header .home-lines .line")].map((one) => one.textContent?.trim());
    const tick = (seq: number, online: boolean | null) => {
      const event: Event = {
        type: "telemetry.tick",
        vramUsedMib: null,
        vramTotalMib: null,
        gpuPercent: null,
        gpuName: null,
        cpuPercent: null,
        online,
        tokensPerSecond: null,
        lastFirstTokenMs: null,
        lastFirstWordMs: null,
        contextUsedTokens: 0,
        contextMaxTokens: 32_768,
      };
      store.receive({ seq, tsMs: seq, turnId: null, event });
      flushSync();
    };
    const all = ["Cherche les dernières nouvelles", "Quels sont mes rappels ?", "Quelles sont mes notes ?"];
    await vi.waitFor(() => expect(buttonNames(root)).toEqual(all));
    store.receive({ seq: 1, tsMs: 1, turnId: null, event: { type: "home.changed", lines: [line("jarvis.weather"), line("jarvis.reminders")] } });

    tick(2, false);
    expect(buttonNames(root)).not.toContain("Cherche les dernières nouvelles");
    expect(buttonNames(root)).toContain("Quels sont mes rappels ?");
    expect(lines()).toEqual(["jarvis.reminders"]);

    // A network the system says nothing about is not « offline ».
    tick(3, null);
    expect(buttonNames(root)).toEqual(all);
    expect(lines()).toEqual(["jarvis.weather", "jarvis.reminders"]);
  });

  it("gives the title the focus a suggestion or a line held as the network goes", async () => {
    const store = restStore("fr");
    const root = render(Fullscreen, { nav: navigator(), store, send: suggestionsSend() });
    await vi.waitFor(() => expect(buttonNames(root)).toHaveLength(3));
    const weather: HomeEntry = { source: "jarvis.weather", lead: null, text: { en: "4 °C", fr: "4 °C" }, untilMs: null, open: "window" };
    store.receive({ seq: 1, tsMs: 1, turnId: null, event: { type: "home.changed", lines: [weather] } });
    flushSync();
    const offline = (online: boolean) => {
      store.state.telemetry = {
        vramUsedMib: null,
        vramTotalMib: null,
        gpuPercent: null,
        gpuName: null,
        cpuPercent: null,
        online,
        tokensPerSecond: null,
        lastFirstTokenMs: null,
        lastFirstWordMs: null,
        contextUsedTokens: 0,
        contextMaxTokens: 32_768,
      };
      flushSync();
    };
    const title = () => root.querySelector("h1");

    // The first of the row goes while two are left.
    root.querySelector<HTMLButtonElement>(".suggestions button")!.focus();
    offline(false);
    await vi.waitFor(() => expect(document.activeElement).toBe(title()));

    offline(true);
    root.querySelector<HTMLButtonElement>("header .home-lines button")!.focus();
    offline(false);
    await vi.waitFor(() => expect(document.activeElement).toBe(title()));
  });

  it("shows at rest and paused, and hides during a response, in minimal view and without a ready model", async () => {
    const store = restStore("fr");
    const root = render(Fullscreen, { nav: navigator(), store, send: suggestionsSend() });
    await vi.waitFor(() =>
      expect(buttonNames(root)).toEqual([
        "Cherche les dernières nouvelles",
        "Quels sont mes rappels ?",
        "Quelles sont mes notes ?",
      ]),
    );

    const receive = (seq: number, event: Event, turnId: string | null = null) => {
      store.receive({ seq, tsMs: seq, turnId, event });
      flushSync();
    };
    receive(1, { type: "listen.state", state: "active" });
    expect(root.querySelector(".suggestions")).toBeNull();
    receive(2, { type: "listen.state", state: "paused" });
    expect(root.querySelector(".suggestions")).not.toBeNull();
    receive(3, { type: "speech.state", speaking: true });
    expect(root.querySelector(".suggestions")).toBeNull();
    receive(4, { type: "speech.state", speaking: false });
    expect(root.querySelector(".suggestions")).not.toBeNull();
    receive(5, { type: "model.health", health: { state: "starting" } });
    expect(root.querySelector(".suggestions")).toBeNull();
    receive(6, { type: "model.health", health: { state: "ready" } });
    expect(root.querySelector(".suggestions")).not.toBeNull();

    receive(7, { type: "turn.started", lang: "fr", input: { source: "text", text: "Quelle heure est-il ?" } }, "t1");
    receive(8, { type: "turn.delta", text: "Il est midi." }, "t1");
    expect(root.querySelector(".suggestions")).toBeNull();
    receive(9, { type: "turn.ended", status: "done", latency: { firstTokenMs: null, firstWordMs: null, totalMs: 100 }, error: null }, "t1");
    // The last answer stays shown at rest, under the row; the voice done with
    // the turn, all of it is written.
    receive(10, { type: "speech.state", speaking: false }, "t1");
    expect(root.querySelector(".suggestions")).not.toBeNull();
    expect(find(root, ".answer").textContent).toContain("Il est midi.");
  });

  it("offers another model once the model is down, in the model's settings", async () => {
    const store = restStore("fr");
    const nav = navigator();
    const open = vi.spyOn(nav, "open");
    const root = render(Fullscreen, { nav, store, send: suggestionsSend() });
    expect(root.querySelector(".choose-model")).toBeNull();
    store.receive({ seq: 1, tsMs: 1, turnId: null, event: { type: "model.health", health: { state: "down", reason: "x" } } });
    flushSync();
    const link = find<HTMLButtonElement>(root, ".bottom .choose-model");
    expect(link.textContent?.trim()).toBe("Choisir un modèle");
    link.click();
    expect(open).toHaveBeenCalledWith({ name: "settings", section: "model" });
    link.focus();
    store.receive({ seq: 2, tsMs: 2, turnId: null, event: { type: "model.health", health: { state: "starting" } } });
    flushSync();
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(root.querySelector(".choose-model")).toBeNull();
    expect(document.activeElement).toBe(root.querySelector("h1"));
  });

  it("hides the row in the minimal view", async () => {
    const root = render(Fullscreen, { nav: navigator(), store: restStore("fr", true), send: suggestionsSend() });
    await new Promise((resolve) => setTimeout(resolve, 0));
    flushSync();
    expect(root.querySelector(".suggestions")).toBeNull();
  });

  it("speaks the settings' language", async () => {
    const root = render(Fullscreen, { nav: navigator(), store: restStore("en"), send: suggestionsSend() });
    await vi.waitFor(() =>
      expect(buttonNames(root)).toEqual(["Search the latest news", "What are my reminders?", "List my notes"]),
    );
  });

  it("sends the visible phrase on a click and gives the focus back to the title once the row goes", async () => {
    const store = restStore("fr");
    const sent: Command[] = [];
    const root = render(Fullscreen, { nav: navigator(), store, send: suggestionsSend(sent) });
    await vi.waitFor(() => expect(root.querySelector(".suggestions button")).not.toBeNull());
    flushSync();
    const button = find<HTMLButtonElement>(root, ".suggestions button");
    button.focus();
    button.click();
    await vi.waitFor(() => expect(button.getAttribute("aria-disabled")).toBeNull());
    expect(sent.filter((command) => command.type === "turn.submit")).toEqual([
      { type: "turn.submit", text: "Cherche les dernières nouvelles", attachments: null },
    ]);

    store.receive({
      seq: 1,
      tsMs: 1,
      turnId: "t1",
      event: { type: "turn.started", lang: "fr", input: { source: "text", text: "Cherche les dernières nouvelles" } },
    });
    flushSync();
    expect(root.querySelector(".suggestions")).toBeNull();
    await vi.waitFor(() => expect(document.activeElement).toBe(find(root, "h1")));
  });

  it("does not start push to talk with Space on a suggestion button", async () => {
    const store = restStore("fr");
    const sent: Command[] = [];
    const root = render(Fullscreen, { nav: navigator(), store, send: suggestionsSend(sent) });
    await vi.waitFor(() => expect(root.querySelector(".suggestions button")).not.toBeNull());
    flushSync();
    const button = find<HTMLButtonElement>(root, ".suggestions button");
    button.focus();
    button.dispatchEvent(new KeyboardEvent("keydown", { key: " ", bubbles: true, cancelable: true }));
    button.dispatchEvent(new KeyboardEvent("keyup", { key: " ", bubbles: true }));
    flushSync();
    expect(sent.filter((command) => command.type === "voice.ptt")).toEqual([]);
  });

  it("leaves a focus the row never held where it is when the row goes", async () => {
    const store = restStore("fr");
    const root = render(Fullscreen, { nav: navigator(), store, send: suggestionsSend() });
    await vi.waitFor(() => expect(root.querySelector(".suggestions button")).not.toBeNull());
    (document.activeElement as HTMLElement | null)?.blur();

    store.receive({ seq: 1, tsMs: 1, turnId: null, event: { type: "listen.state", state: "active" } });
    flushSync();
    expect(root.querySelector(".suggestions")).toBeNull();
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(document.activeElement).toBe(document.body);
  });

  it("offers an account linked since the screen opened", async () => {
    const store = restStore("fr");
    let connections: CommandOutcome = CONNECTIONS;
    const base = suggestionsSend();
    const send: Send = async (command) => (command.type === "connection.list" ? connections : base(command));
    const root = render(Fullscreen, { nav: navigator(), store, send });
    await vi.waitFor(() => expect(buttonNames(root)).toContain("Quels sont mes rappels ?"));

    const state = {
      status: "connected" as const,
      tools: [{ name: "search_threads", description: "", effect: { changes: true, reversible: true, leaves: true, ask: "default" as const }, suggestion: { en: "Search my e-mails", fr: "Cherche dans mes e-mails" } }],
    };
    connections = {
      status: "connections",
      connections: [
        {
          connection: { kind: "online", id: "gmail", name: "Gmail", url: "https://example.test/mcp/v1", publisher: "Google" },
          state,
        },
      ],
    };
    store.receive({
      seq: 1,
      tsMs: 1,
      turnId: null,
      event: { type: "connection.state", connectionId: "gmail", state },
    });
    await vi.waitFor(() => expect(buttonNames(root)[0]).toBe("Cherche dans mes e-mails"));
  });

  it("re-reads plugins and connections after lost events without flashing aria-busy, and ignores stale answers", async () => {
    const store = restStore("fr");
    const allPlugins = (PLUGINS as Extract<CommandOutcome, { status: "plugins" }>).plugins;
    const remindersDisabled: CommandOutcome = {
      status: "plugins",
      plugins: allPlugins.map((info) =>
        info.manifest.plugin.id === "jarvis.reminders" ? { ...info, state: { status: "disabled" } } : info,
      ),
    };
    const gmailConnected: CommandOutcome = {
      status: "connections",
      connections: [
        {
          connection: { kind: "online", id: "gmail", name: "Gmail", url: "https://example.test/mcp/v1", publisher: "Google" },
          state: {
            status: "connected",
            tools: [{ name: "search_threads", description: "", effect: { changes: true, reversible: true, leaves: true, ask: "default" as const }, suggestion: { en: "Search my e-mails", fr: "Cherche dans mes e-mails" } }],
          },
        },
      ],
    };

    const pluginQueue: Array<() => Promise<CommandOutcome>> = [async () => PLUGINS];
    const connectionQueue: Array<() => Promise<CommandOutcome>> = [async () => gmailConnected];
    let pluginCalls = 0;
    let connectionCalls = 0;
    const send: Send = async (command) => {
      if (command.type === "plugin.list") {
        pluginCalls += 1;
        return (pluginQueue.shift() ?? (async () => PLUGINS))();
      }
      if (command.type === "connection.list") {
        connectionCalls += 1;
        return (connectionQueue.shift() ?? (async () => CONNECTIONS))();
      }
      if (command.type === "permission.settings") return PERMISSIONS;
      return noPlugins();
    };

    const root = render(Fullscreen, { nav: navigator(), store, send });
    await vi.waitFor(() => {
      expect(root.querySelector('[data-plugin="jarvis.reminders"]')).not.toBeNull();
      expect(buttonNames(root)).toContain("Cherche dans mes e-mails");
    });
    expect(find(root, ".side").getAttribute("aria-busy")).toBe("false");
    expect(pluginCalls).toBe(1);
    expect(connectionCalls).toBe(1);

    // A snapshot with no lost events keeps the lists as they are.
    const snapshot = startSnapshot();
    const kept = {
      ...snapshot.status.settings,
      language: "fr" as const,
      reducedMotion: true,
    };
    store.reload({
      ...snapshot,
      missed: 0,
      seq: 10,
      tsMs: 1_000,
      status: { ...snapshot.status, listen: "idle", speaking: false, model: { state: "ready" }, settings: kept },
    });
    flushSync();
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(pluginCalls).toBe(1);
    expect(connectionCalls).toBe(1);

    // Lag #1 starts slow reads; lag #2 starts newer reads that finish first.
    let resolveStalePlugins: (outcome: CommandOutcome) => void = () => {};
    let resolveStaleConnections: (outcome: CommandOutcome) => void = () => {};
    pluginQueue.push(
      () => new Promise<CommandOutcome>((resolve) => (resolveStalePlugins = resolve)),
      async () => remindersDisabled,
    );
    connectionQueue.push(
      () => new Promise<CommandOutcome>((resolve) => (resolveStaleConnections = resolve)),
      async () => CONNECTIONS,
    );

    store.reload({
      ...snapshot,
      missed: 3,
      seq: 20,
      tsMs: 2_000,
      status: { ...snapshot.status, listen: "idle", speaking: false, model: { state: "ready" }, settings: kept },
    });
    flushSync();
    // Re-reading never flips the bar back to loading.
    expect(find(root, ".side").getAttribute("aria-busy")).toBe("false");
    expect(pluginCalls).toBe(2);
    expect(connectionCalls).toBe(2);

    store.reload({
      ...snapshot,
      missed: 4,
      seq: 30,
      tsMs: 3_000,
      status: { ...snapshot.status, listen: "idle", speaking: false, model: { state: "ready" }, settings: kept },
    });
    flushSync();
    await vi.waitFor(() => {
      expect(root.querySelector('[data-plugin="jarvis.reminders"]')).toBeNull();
      expect(buttonNames(root)).not.toContain("Cherche dans mes e-mails");
    });
    expect(pluginCalls).toBe(3);
    expect(connectionCalls).toBe(3);

    // The older answers from lag #1 arrive last and must be ignored.
    resolveStalePlugins(PLUGINS);
    resolveStaleConnections(gmailConnected);
    await new Promise((resolve) => setTimeout(resolve, 0));
    flushSync();
    expect(root.querySelector('[data-plugin="jarvis.reminders"]')).toBeNull();
    expect(buttonNames(root)).not.toContain("Cherche dans mes e-mails");
  });

  it("keeps the lists shown when the re-read after lost events fails", async () => {
    const store = restStore("fr");
    let reachable = true;
    const gmailConnected: CommandOutcome = {
      status: "connections",
      connections: [
        {
          connection: { kind: "online", id: "gmail", name: "Gmail", url: "https://example.test/mcp/v1", publisher: "Google" },
          state: { status: "connected", tools: [{ name: "search_threads", description: "", effect: { changes: true, reversible: true, leaves: true, ask: "default" as const }, suggestion: { en: "Search my e-mails", fr: "Cherche dans mes e-mails" } }] },
        },
      ],
    };
    const send: Send = async (command) => {
      if (command.type === "permission.settings") return PERMISSIONS;
      if (command.type === "plugin.list" || command.type === "connection.list") {
        if (!reachable) throw new Error("no core");
        return command.type === "plugin.list" ? PLUGINS : gmailConnected;
      }
      return noPlugins();
    };
    const root = render(Fullscreen, { nav: navigator(), store, send });
    await vi.waitFor(() => {
      expect(root.querySelector('[data-plugin="jarvis.reminders"]')).not.toBeNull();
      expect(buttonNames(root)).toContain("Cherche dans mes e-mails");
    });

    reachable = false;
    const snapshot = startSnapshot();
    const settings = { ...snapshot.status.settings, language: "fr" as const, reducedMotion: true };
    const status = { ...snapshot.status, listen: "idle" as const, speaking: false, model: { state: "ready" as const }, settings };
    store.reload({ ...snapshot, missed: 3, seq: 20, tsMs: 2_000, status });
    flushSync();
    await new Promise((resolve) => setTimeout(resolve, 0));
    flushSync();
    expect(root.querySelector('[data-plugin="jarvis.reminders"]')).not.toBeNull();
    expect(buttonNames(root)).toContain("Cherche dans mes e-mails");
  });
});
