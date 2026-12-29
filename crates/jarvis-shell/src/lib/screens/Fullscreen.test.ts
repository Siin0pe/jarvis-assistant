// @vitest-environment happy-dom
// The full screen's corner actions: the settings and the history open from
// the header, and « Réduire en orbe » does what Escape does (tested in
// `MainWindow.test.ts`). A fresh
// store reads the recorded settings and the registered shortcuts from its
// first snapshot.
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import { loadFixture } from "../demo/fixtures";
import { NOTICES, cardPlace, narrowCore } from "../fullscreen/stage";
import { IDLE_HIDE_MS } from "../fullscreen/exchanges/visibility";
import { Navigator } from "../nav/navigator.svelte";
import { DEFAULT_SECTION } from "../nav/screen";
import noticeStack from "../notices/NoticeStack.svelte?raw";
import { CLOSED_KEY } from "../notices/update";
import onboardingFixture from "../protocol/fixtures/outcomes/onboarding.get.json";
import pluginList from "../protocol/fixtures/outcomes/plugin.list.json";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { Event } from "../protocol/Event";
import type { Feed } from "../protocol/Feed";
import type { OnboardingState } from "../protocol/OnboardingState";
import { HudStore } from "../stores/hud.svelte";
import type { Snapshot } from "../stores/source";
import { settings } from "../stores/test/settings";
import type { UpcomingItem } from "../protocol/UpcomingItem";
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
    const button = find<HTMLButtonElement>(root, 'button[aria-label="Réduire en orbe"]');
    expect(button.type).toBe("button");
    button.click();
    expect(windows.reduce).toHaveBeenCalledOnce();
    expect(windows.restore).not.toHaveBeenCalled();
    expect(nav.screen).toEqual({ name: "fullscreen" });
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

    // Typing still works: a letter opens the field.
    press("keydown", { key: "b" });
    flushSync();
    expect(find<HTMLInputElement>(root, "footer input").value).toBe("b");
  });

  it("names the key in the help", () => {
    expect(fullscreen().root.textContent).toContain("Parler, touche maintenue");
  });
});

describe("« Arrêter » beside the entry", () => {
  it("shows while Jarvis speaks, and is named for the pause while he only listens", () => {
    const store = new HudStore({ now: () => 0 });
    const snapshot = startSnapshot();
    store.reload({ ...snapshot, status: { ...snapshot.status, listen: "idle", speaking: false } });
    const root = render(Fullscreen, { nav: navigator(), store, send: async () => noPlugins() });
    const names = () => [...root.querySelectorAll("footer .composer button")].map((b) => b.textContent?.trim());
    const receive = (seq: number, event: Event) => {
      store.receive({ seq, tsMs: seq, turnId: null, event });
      flushSync();
    };
    expect(names()).toEqual(["Écrire"]);
    receive(1, { type: "listen.state", state: "active" });
    expect(names()).toEqual(["Écrire", "Mettre l'écoute en pause"]);
    receive(2, { type: "speech.state", speaking: true });
    expect(names()).toEqual(["Écrire", "Arrêter"]);
  });
});

describe("« Parler » beside the microphone", () => {
  it("sits between the microphone icon and « Écrire », follows the core's state, and sends listen.wake", async () => {
    const store = new HudStore({ now: () => 0 });
    const snapshot = startSnapshot();
    store.reload({ ...snapshot, status: { ...snapshot.status, listen: "idle", speaking: false } });
    const sent: Command[] = [];
    const send: Send = async (command) => {
      sent.push(command);
      return command.type === "listen.wake" ? { status: "accepted" } : noPlugins();
    };
    const root = render(Fullscreen, { nav: navigator(), store, send });
    sent.length = 0;

    const entryButtons = () =>
      [...root.querySelectorAll("footer .entry button")].map(
        (b) => b.getAttribute("aria-label") ?? b.textContent?.trim(),
      );
    const receive = (seq: number, event: Event) => {
      store.receive({ seq, tsMs: seq, turnId: null, event });
      flushSync();
    };

    expect(entryButtons()).toEqual(["Couper le micro", "Parler", "Écrire"]);
    find<HTMLButtonElement>(root, "footer .talk .button").click();
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(sent).toEqual([{ type: "listen.wake" }]);

    receive(1, { type: "listen.state", state: "active" });
    expect(entryButtons()).toEqual(["Couper le micro", "Je t'écoute", "Écrire", "Mettre l'écoute en pause"]);

    receive(2, { type: "speech.state", speaking: true });
    const speaking = find<HTMLButtonElement>(root, "footer .talk .button");
    expect(speaking.textContent?.trim()).toBe("Parler");
    expect(speaking.hasAttribute("aria-disabled")).toBe(false);

    receive(3, { type: "voice.mode", mode: "muted" });
    const muted = find<HTMLButtonElement>(root, "footer .talk .button");
    expect(muted.textContent?.trim()).toBe("Micro coupé");
    expect(muted.getAttribute("aria-disabled")).toBe("true");

    receive(4, { type: "voice.mode", mode: "listen" });
    receive(5, { type: "voice.health", health: { state: "no_device" } });
    const noMic = find<HTMLButtonElement>(root, "footer .talk .button");
    expect(noMic.textContent?.trim()).toBe("Aucun micro");
    expect(noMic.getAttribute("aria-disabled")).toBe("true");

    receive(6, { type: "voice.health", health: { state: "ready" } });
    receive(7, { type: "voice.mode", mode: "ptt" });
    expect(find(root, "footer .hold .button").textContent?.trim()).toBe("Maintenir pour parler");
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

describe("what comes next, under the clock", () => {
  const NOW = new Date(2026, 11, 1, 9, 42).getTime();
  const at = (day: number, hour: number, minute: number) => new Date(2026, 11, day, hour, minute).getTime();

  /** The full screen at `NOW` on a core with `settings` recorded, then `next` pushed. */
  function shown(next: UpcomingItem | null, hideUpcoming = false): HTMLElement {
    const store = new HudStore({ now: () => 0 });
    const recorded = settings();
    store.state.settings = { ...recorded, display: { ...recorded.display, hideUpcoming } };
    const root = render(Fullscreen, { nav: navigator(), store, send: async () => noPlugins(), wallClock: { now: () => NOW } });
    store.receive({ seq: 1, tsMs: 0, turnId: null, event: { type: "upcoming.changed", next } });
    flushSync();
    return root;
  }

  const line = (root: HTMLElement) => root.querySelector("header .upcoming")?.textContent?.replace(/\s+/g, " ").trim();

  it("a_reminder_is_pushed_and_shown", () => {
    const today = shown({ atMs: at(1, 10, 30), title: "Appeler <b>Alex</b>" });
    expect(line(today)).toBe(`${texts.upcoming.label} 10:30 Appeler <b>Alex</b>`);
    expect(today.querySelector("header .upcoming b")).toBeNull();
    expect(line(shown({ atMs: at(2, 9, 0), title: "Payer" }))).toContain("2 déc. 09:00 Payer");
  });

  it("nothing_to_come_shows_nothing", () => {
    expect(shown(null).querySelector("header .upcoming")).toBeNull();
    expect(shown({ atMs: at(1, 9, 41), title: "Passé" }).querySelector("header .upcoming")).toBeNull();
  });

  it("a_hidden_line_shows_nothing", () => {
    const root = shown({ atMs: at(1, 10, 30), title: "Appeler Alex" }, true);
    expect(root.querySelector("header .upcoming")).toBeNull();
    expect(root.textContent).not.toContain("Appeler Alex");
  });
});

describe("recent exchanges on the right of the full screen", () => {
  it("the_zone_leaves_the_orb_and_answer_in_place", () => {
    const store = new HudStore({ now: () => 12_000 });
    store.reload(startSnapshot());
    const nav = navigator();
    const root = render(Fullscreen, { nav, store, send: async () => noPlugins() });

    const stageBefore = find<HTMLElement>(root, ".stage").getAttribute("style");
    const bottomBefore = find<HTMLElement>(root, ".bottom").getAttribute("style");
    expect(root.querySelector("aside.exchanges")).toBeNull();

    store.receive({
      seq: 1,
      tsMs: 10_000,
      turnId: null,
      event: {
        type: "session.changed",
        exchanges: [
          { turnId: "t1", request: "Quelle heure est-il ?", answer: "Il est 9 h 30.", lang: "fr" },
          { turnId: "t2", request: "Météo ?", answer: "Ciel dégagé.", lang: "fr" },
        ],
      },
    });
    store.receive({ seq: 2, tsMs: 11_000, turnId: "t3", event: { type: "turn.started", lang: "fr", input: { source: "text", text: "Et demain ?" } } });
    store.receive({ seq: 3, tsMs: 11_500, turnId: "t3", event: { type: "turn.delta", text: "Pluie." } });
    store.receive({
      seq: 4,
      tsMs: 12_000,
      turnId: "t3",
      event: { type: "turn.ended", status: "done", latency: { firstTokenMs: 500, firstWordMs: null, totalMs: 1000 }, error: null },
    });
    flushSync();

    // The orb's stage and the bottom answer stay untouched.
    expect(find<HTMLElement>(root, ".stage").getAttribute("style")).toBe(stageBefore);
    expect(find<HTMLElement>(root, ".bottom").getAttribute("style")).toBe(bottomBefore);
    // The 2 earlier exchanges show on the right; t3 stays only at the bottom.
    const items = root.querySelectorAll("aside.exchanges li.item");
    expect(items).toHaveLength(2);
    expect(root.querySelector("aside.exchanges")?.textContent).not.toContain("Et demain ?");

    // « Tout l'historique » opens the history screen.
    find<HTMLButtonElement>(root, "aside.exchanges button.history").click();
    expect(nav.screen).toEqual({ name: "history" });
  });

  it("hides recent exchanges when a notice or confirmation card opens", () => {
    const store = new HudStore({ now: () => 12_000 });
    store.reload(startSnapshot());
    const root = render(Fullscreen, { nav: navigator(), store, send: async () => noPlugins() });

    store.receive({
      seq: 1,
      tsMs: 10_000,
      turnId: null,
      event: {
        type: "session.changed",
        exchanges: [{ turnId: "t1", request: "Bonjour", answer: "Salut.", lang: "fr" }],
      },
    });
    flushSync();
    expect(root.querySelector("aside.exchanges")).not.toBeNull();

    // A notice hides the zone completely.
    store.receive({
      seq: 2,
      tsMs: 11_000,
      turnId: null,
      event: {
        type: "notice",
        notice: { id: "n1", pluginId: null, level: "info", text: "Rappel.", spoken: false, actions: [] },
      },
    });
    flushSync();
    expect(root.querySelector("aside.exchanges")).toBeNull();

    // Closing the notice brings it back.
    store.receive({ seq: 3, tsMs: 11_500, turnId: null, event: { type: "notice.closed", id: "n1" } });
    flushSync();
    expect(root.querySelector("aside.exchanges")).not.toBeNull();

    // A confirmation card hides the zone completely.
    store.receive({ seq: 4, tsMs: 11_600, turnId: "t2", event: { type: "turn.started", lang: "fr", input: { source: "text", text: "supprime" } } });
    store.receive({
      seq: 5,
      tsMs: 11_700,
      turnId: "t2",
      event: {
        type: "permission.request",
        request: { plan: { id: "p1", calls: [], announcement: "", untrustedSources: [] }, always: "never", spokenYes: true },
      },
    });
    flushSync();
    expect(root.querySelector("aside.exchanges")).toBeNull();
  });

  it("restores recent exchanges once a downloaded update notice is dismissed and paints under the function bar", () => {
    try {
      localStorage.removeItem(CLOSED_KEY);
      const store = new HudStore({ now: () => 12_000 });
      const snapshot = startSnapshot();
      store.reload({
        ...snapshot,
        status: { ...snapshot.status, update: { phase: "ready", version: "0.2.0", notes: "", sizeBytes: null } },
      });
      const root = render(Fullscreen, { nav: navigator(), store, send: async () => noPlugins() });

      store.receive({
        seq: 1,
        tsMs: 10_000,
        turnId: null,
        event: {
          type: "session.changed",
          exchanges: [{ turnId: "t1", request: "Bonjour", answer: "Salut.", lang: "fr" }],
        },
      });
      flushSync();
      // The open update notice hides recent exchanges.
      expect(root.querySelector("aside.exchanges")).toBeNull();

      // Dismissing the update notice brings recent exchanges back while keeping the gear mark.
      find<HTMLButtonElement>(root, 'button[aria-label="Fermer : Version 0.2.0 prête"]').click();
      flushSync();
      expect(root.querySelector("aside.exchanges")).not.toBeNull();
      expect(root.querySelector('button[aria-label="Réglages · mise à jour prête"] .mark')).not.toBeNull();
      // Recent exchanges sit before the function bar in DOM order so a right-side bar stays on top.
      expect(
        [...root.querySelectorAll(".fullscreen > aside.exchanges, .fullscreen > .side")].map((el) => el.tagName),
      ).toEqual(["ASIDE", "DIV"]);
    } finally {
      localStorage.removeItem(CLOSED_KEY);
    }
  });

  it("stays faded when a notice closes after the idle minute elapsed", () => {
    let nowMs = 12_000;
    const store = new HudStore({ now: () => nowMs });
    const snapshot = startSnapshot();
    store.reload({ ...snapshot, status: { ...snapshot.status, listen: "idle", speaking: false } });
    const root = render(Fullscreen, { nav: navigator(), store, send: async () => noPlugins() });

    store.receive({
      seq: 1,
      tsMs: 10_000,
      turnId: null,
      event: {
        type: "session.changed",
        exchanges: [{ turnId: "t1", request: "Bonjour", answer: "Salut.", lang: "fr" }],
      },
    });
    store.receive({
      seq: 2,
      tsMs: 11_000,
      turnId: null,
      event: {
        type: "notice",
        notice: { id: "n1", pluginId: null, level: "info", text: "Rappel.", spoken: false, actions: [] },
      },
    });
    flushSync();
    expect(root.querySelector("aside.exchanges")).toBeNull();

    // More than 1 minute passes while the notice blocks the column.
    nowMs = 10_000 + IDLE_HIDE_MS + 5_000;
    store.receive({ seq: 3, tsMs: nowMs, turnId: null, event: { type: "notice.closed", id: "n1" } });
    flushSync();

    const panel = find(root, "aside.exchanges .panel");
    expect(panel.classList.contains("faded")).toBe(true);
    expect(panel.getAttribute("aria-hidden")).toBe("true");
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

  it("is switched during an answer, the text and the draft kept", async () => {
    const { root } = mid(false, "Et dem");
    expect(root.querySelector('dl[aria-label="Mesures"]')).not.toBeNull();
    const answer = find(root, ".bottom");
    const field = find<HTMLInputElement>(root, ".entry input");
    expect(answer.textContent?.replace(/\s+/g, " ")).toContain("Lyon");

    button(root, MINIMAL)!.click();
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

    button(root, ALL)!.click();
    await settle();
    expect(button(root, SETTINGS)).not.toBeNull();
    expect(find(root, ".side").hidden).toBe(false);
    expect(field.value).toBe("Et dem");
  });

  it("leaves the focus where it was when its button is clicked", () => {
    const { root } = mid();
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

  it("is switched by Ctrl+E, once per press, at the revision read last", async () => {
    const { root, sent } = mid();
    ctrlE();
    await settle();
    // Once the first is taken: a change on its way would ignore it anyway.
    ctrlE({ repeat: true });
    await settle();
    expect(button(root, ALL)).not.toBeNull();
    ctrlE();
    await settle();
    expect(button(root, MINIMAL)).not.toBeNull();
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
    expect(button(root, ALL)).not.toBeNull();
    expect(button(root, SETTINGS)).toBeNull();
    expect(root.querySelector(".entry .open")).toBeNull();
  });

  it("keeps the card, a message and the model's failure on screen", () => {
    const { root, receive } = mid(true);
    receive({ type: "notice", notice: { id: "n1", pluginId: null, level: "warning", text: "Panne.", spoken: false, actions: [] } }, null);
    receive({ type: "model.health", health: { state: "down", reason: "stopped" } }, null);
    receive({
      type: "permission.request",
      request: { plan: { id: "p1", calls: [], announcement: "", untrustedSources: [] }, always: "never", spokenYes: true },
    });
    expect(find(root, ".notices").textContent).toContain("Panne.");
    expect(find(root, "header [role='status']").textContent?.trim()).not.toBe("");
    expect(find(root, ".approval").querySelector("button")).not.toBeNull();
    expect(root.querySelector(".approval")?.closest("[hidden]")).toBeNull();
  });

  it("stops an answer but never offers to pause, and shows a cut microphone", () => {
    const { root, receive } = mid(true);
    const entry = () => find(root, ".entry").textContent ?? "";
    expect(entry()).toContain(texts.entry.stop);
    expect(find(root, ".entry .microphone").closest("[hidden]")).not.toBeNull();

    receive({ type: "turn.ended", status: "done", latency: { firstTokenMs: 1, firstWordMs: null, totalMs: 1 }, error: null });
    receive({ type: "speech.state", speaking: false }, null);
    expect(entry()).not.toContain(texts.entry.stop);
    expect(entry()).not.toContain(texts.entry.pause);

    receive({ type: "voice.mode", mode: "muted" }, null);
    expect(find(root, ".entry .microphone").closest("[hidden]")).toBeNull();
  });

  it("says that the microphone is missing or failed", () => {
    const { root, receive } = mid(true);
    const hidden = () => find(root, ".entry .microphone").closest("[hidden]") !== null;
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

describe("the action's card", () => {
  const LIST = pluginList as unknown as Extract<CommandOutcome, { status: "plugins" }>;
  /** The core's list, the reminders named in both languages. */
  const PLUGINS: CommandOutcome = {
    ...LIST,
    plugins: LIST.plugins.map((info) => {
      const { plugin } = info.manifest;
      if (plugin.id !== "jarvis.reminders") return info;
      return { ...info, manifest: { ...info.manifest, plugin: { ...plugin, name: { en: "Reminders", fr: "Rappels" } } } };
    }),
  };
  const CONNECTIONS: CommandOutcome = {
    status: "connections",
    connections: [
      {
        connection: { kind: "online", id: "demo-calendar", name: "Google Agenda", url: "https://example.com", publisher: "Google" },
        state: { status: "connected", tools: [] },
      },
    ],
  };
  const send: Send = async (command) => {
    if (command.type === "plugin.list") return PLUGINS;
    return command.type === "connection.list" ? CONNECTIONS : noPlugins();
  };

  /** The full screen on the core's stream of four actions, played to `atMs`. */
  async function at(atMs: number, minimalView = false) {
    const events = (await loadFixture("action_cards"))!;
    const start = events[0].tsMs;
    let now = start + atMs;
    const store = new HudStore({ now: () => now });
    const snapshot = startSnapshot();
    const display = { ...snapshot.status.settings.display, minimalView };
    store.reload({ ...snapshot, status: { ...snapshot.status, settings: { ...snapshot.status.settings, language: "fr", display, reducedMotion: true } } });
    const rest = [...events];
    const play = (toMs: number) => {
      now = start + toMs;
      while (rest.length > 0 && rest[0].tsMs <= now) store.receive(rest.shift()!);
      flushSync();
    };
    play(atMs);
    const open = async () => {
      const root = render(Fullscreen, { nav: navigator(), store, send });
      await settle();
      return root;
    };
    return { play, open, root: await open() };
  }

  const settle = async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
    flushSync();
  };
  const words = (root: HTMLElement) => root.querySelector(".action-card")?.textContent.replace(/\s+/g, " ").trim() ?? null;
  const close = (root: HTMLElement) => find<HTMLButtonElement>(root, ".action-card button");

  function sized(width: number, height: number): void {
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(width);
    vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(height);
  }

  beforeEach(() => {
    localStorage.clear();
    // happy-dom lays nothing out: the card needs a window's size.
    sized(1280, 800);
  });
  afterEach(() => {
    vi.restoreAllMocks();
    localStorage.clear();
  });

  it("keeps the notices clear of the card on the smallest window", async () => {
    sized(960, 600);
    const { root } = await at(6_000);
    const { style } = find(root, ".notices");
    expect(style.getPropertyValue("--notices-width")).toBe("304px");
    expect(style.right).toBe(`${NOTICES.margin}px`);
    // happy-dom lays nothing out: the stack's own style takes that width, or its own elsewhere.
    expect(noticeStack).toContain(`width: var(--notices-width, ${NOTICES.width}px);`);
  });

  it("follows the core: running, done, then the next action's own end", async () => {
    const { play, root } = await at(2_000);
    expect(words(root)).toContain("Rappels En cours Créer le rappel « appeler le garage »");
    play(6_000);
    expect(words(root)).toContain("Rappels ✓ Rappel créé : « appeler le garage »");
    // The next request, then its question.
    play(8_000);
    expect(words(root)).toBeNull();
    play(9_000);
    expect(words(root)).toBeNull();
    play(12_000);
    expect(words(root)).toContain("Documents Office ✕ Refusé : Modifier budget.docx");
    play(17_000);
    expect(words(root)).toBeNull();
    play(18_000);
    expect(words(root)).toContain("Fichiers et écran ✕ Échec : Déplacer facture.pdf vers Compta");
    play(28_000);
    expect(words(root)).toContain("Google Agenda ✓ Événement créé");
  });

  it("is in place at once with less motion", async () => {
    const { root } = await at(905);
    expect(find(root, ".action-card .card").style.opacity).toBe("1");
  });

  it("sits on a small window's own core", async () => {
    sized(960, 600);
    const { root } = await at(2_000);
    const card = find(root, ".action-card .card");
    const place = cardPlace(960, 600, narrowCore(960, 600))!;
    expect(Number.parseFloat(card.style.top)).toBeCloseTo(place.centreY, 3);
    expect(card.style.width).toBe("240px");
  });

  it("stays closed when the screen comes back, until the next action", async () => {
    const { open, play, root } = await at(6_000);
    close(root).focus();
    close(root).click();
    await settle();
    expect(words(root)).toBeNull();
    expect(document.activeElement).toBe(find(root, "h1"));
    const again = await open();
    expect(words(again)).toBeNull();
    play(12_000);
    expect(words(again)).toContain("Refusé");
  });

  it("keeps the focus on its button when the action ends, and gives it to the heading when it goes", async () => {
    const { play, root } = await at(2_000);
    const button = close(root);
    button.focus();
    play(6_000);
    expect(document.activeElement).toBe(button);
    play(8_000);
    await settle();
    expect(document.activeElement).toBe(find(root, "h1"));
  });

  it("leaves the focus to the question that takes its place", async () => {
    const { play, root } = await at(6_000);
    close(root).focus();
    play(8_500);
    await settle();
    expect(document.activeElement?.closest(".approval")).not.toBeNull();
  });

  it("is hidden in the minimal view", async () => {
    const { root } = await at(6_000, true);
    expect(words(root)).toBeNull();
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
      tools: [{ name: "search_threads", description: "", confirm: "online_service" as const }],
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
            tools: [{ name: "search_threads", description: "", confirm: "online_service" }],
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
          state: { status: "connected", tools: [{ name: "search_threads", description: "", confirm: "online_service" }] },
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
