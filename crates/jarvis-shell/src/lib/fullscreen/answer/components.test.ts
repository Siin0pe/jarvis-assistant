// @vitest-environment happy-dom
// The bottom of the full screen: the answer written from the
// deltas, a stopped or failed turn, and the entry with its one button.
import { flushSync, tick, type ComponentProps } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../../bridge/send";
import type { Clock } from "../../clock";
import { loadFixture } from "../../demo/fixtures";
import type { Command } from "../../protocol/Command";
import type { CommandOutcome } from "../../protocol/CommandOutcome";
import { apply, initialState, type HudState, type TurnView } from "../../stores/hud";
import { find, render } from "../../ui/test/mount";
import { pushToTalk } from "../microphone/hold";
import Answer from "./Answer.svelte";
import Composer from "./Composer.svelte";
import { canAnswer } from "./entry";
import { FULL_SIZE_CHARS, answerSize, lineChars } from "./size";
import { liveProps, liveState } from "./test/live.svelte";

/** The state at `atMs` after a fixture's first event, and a clock stopped there. */
async function replay(name: string, atMs: number): Promise<{ state: HudState; clock: Clock }> {
  const events = await loadFixture(name);
  if (events === null) throw new Error(`no fixture ${name}`);
  const state = initialState();
  const now = events[0].tsMs + atMs;
  for (const e of events) if (e.tsMs <= now) apply(state, e);
  return { state, clock: { now: () => now } };
}

function turnOf(state: HudState): TurnView {
  if (state.turn === null) throw new Error("no turn");
  return state.turn;
}

function answerText(root: HTMLElement): string {
  return [...root.querySelectorAll(".word")].map((w) => w.textContent).join(" ");
}

describe("the answer", () => {
  it("shows the request between quotes and the words put together from the deltas", async () => {
    const { state, clock } = await replay("answer_stream", 10_000);
    const root = render(Answer, { turn: turnOf(state), clock });
    expect(find(root, ".request").textContent).toBe("« Cherche les derniers résultats du build et résume-moi les erreurs. »");
    expect(answerText(root)).toBe(turnOf(state).text);
    expect(root.querySelector(".caret")).toBeNull();
  });

  it("writes word by word: at an instant, only the words due, the last one fading in", async () => {
    // The first delta arrives 1.3 s in; words then come 90 ms apart.
    const { state, clock } = await replay("answer_stream", 1_300 + 2 * 90 + 50);
    const root = render(Answer, { turn: turnOf(state), clock });
    const words = [...root.querySelectorAll<HTMLElement>(".word")];
    expect(words.map((w) => w.textContent)).toEqual(["Deux", "tests", "d'intégration"]);
    // Shown at 1.3 s, 1.39 s and 1.48 s, each fading in over 250 ms.
    expect(words.map((w) => Number(w.style.opacity))).toEqual([230 / 250, 140 / 250, 50 / 250]);
    expect(root.querySelector(".caret")).not.toBeNull();
  });

  it("shows every word at once when the core asks for less motion", async () => {
    const { state, clock } = await replay("answer_stream", 1_300 + 2 * 90 + 50);
    const root = render(Answer, { turn: turnOf(state), clock, reducedMotion: true });
    const words = [...root.querySelectorAll<HTMLElement>(".word")];
    expect(words.map((w) => w.textContent)).toEqual(turnOf(state).answer.words.map((w) => w.text));
    // No word is left fading in.
    expect(words.every((w) => w.style.opacity === "")).toBe(true);
  });

  it("keeps writing the words still due after the turn ended", async () => {
    // `typed_stop` ends 4.71 s in, while words are still paced 90 ms apart.
    const events = await loadFixture("typed_stop");
    if (events === null) throw new Error("no fixture typed_stop");
    const state = liveState();
    let now = events[0].tsMs;
    const start = events.findIndex((e) => e.event.type === "turn.started");
    const end = events.findIndex((e) => e.event.type === "turn.ended");
    for (const e of events.slice(0, start + 1)) apply(state, e);
    const root = render(Answer, { turn: turnOf(state), clock: { now: () => now } });
    // The deltas arrive while the answer is shown, as from the core.
    for (const e of events.slice(start + 1, end)) {
      now = e.tsMs;
      apply(state, e);
      flushSync();
    }
    now = events[end].tsMs;
    const total = turnOf(state).answer.words.length;
    expect(root.querySelectorAll(".word").length).toBeLessThan(total);
    apply(state, events[end]);
    flushSync();
    now += 2_000;
    await vi.waitFor(() => expect(root.querySelectorAll(".word").length).toBe(total));
  });

  it("says when the turn was stopped, after the words it had", async () => {
    const { state, clock } = await replay("typed_stop", 10_000);
    const root = render(Answer, { turn: turnOf(state), clock });
    expect(answerText(root)).toMatch(/^La réunion de lundi .* les tests$/);
    expect(find(root, "[role=status]").textContent).toBe("Réponse arrêtée.");
    expect(root.querySelector(".caret")).toBeNull();
  });

  it("keeps a status region mounted, empty, and fills it when the turn ends", async () => {
    const events = await loadFixture("typed_stop");
    if (events === null) throw new Error("no fixture typed_stop");
    const state = liveState();
    const start = events.findIndex((e) => e.event.type === "turn.started");
    const end = events.findIndex((e) => e.event.type === "turn.ended");
    for (const e of events.slice(0, start + 1)) apply(state, e);
    const root = render(Answer, { turn: turnOf(state), clock: { now: () => events[end].tsMs } });
    // Present and silent while the turn runs, so its text is announced when it comes.
    expect(find(root, "[role=status]").textContent).toBe("");
    apply(state, events[end]);
    flushSync();
    expect(find(root, "[role=status]").textContent).toBe("Réponse arrêtée.");
  });

  it("says the turn failed, in the user's words", async () => {
    const { state, clock } = await replay("failed_turn", 1_500);
    const status = find(render(Answer, { turn: turnOf(state), clock }), "[role=status]");
    expect(status.textContent).toBe("La réponse a échoué.");
    expect(status.dataset.tone).toBe("error");
  });

  it("writes a short answer at the mockup's size", async () => {
    const { state, clock } = await replay("answer_stream", 10_000);
    const root = render(Answer, { turn: turnOf(state), clock });
    expect(find(root, ".answer").classList.contains("compact")).toBe(false);
  });

  it("counts the same characters on a line while the text and its width grow together", async () => {
    expect(lineChars(1)).toBe(60);
    expect(lineChars(1.2)).toBe(60);
    // Under its floor of 18 px, the text stops shrinking and its width does not.
    expect(lineChars(0.8)).toBe(56);
    // A box half the reading width, beside a card, holds lines half as long.
    expect(lineChars(1, 320)).toBe(30);
    const { state, clock } = await replay("answer_stream", 10_000);
    const root = render(Answer, { turn: turnOf(state), clock, perLine: 1 });
    expect(find(root, ".answer").classList.contains("compact")).toBe(true);
    const words = [{ text: "a".repeat(230) }];
    expect(answerSize(words, 4, 0, lineChars(1))).toBe("full");
    expect(answerSize(words, 4, 0, lineChars(0.8))).toBe("compact");
  });

  it("writes a long answer smaller, and it stays reachable by the keyboard", async () => {
    const { state, clock } = await replay("long_answer", 60_000);
    expect(turnOf(state).text.length).toBeGreaterThan(FULL_SIZE_CHARS);
    const root = render(Answer, { turn: turnOf(state), clock });
    const answer = find(root, ".answer");
    expect(answer.classList.contains("compact")).toBe(true);
    expect(answer.tabIndex).toBe(0);
  });

  it("fades the words below when the user scrolled up, as it does the words above", async () => {
    const { state, clock } = await replay("long_answer", 60_000);
    const root = render(Answer, { turn: turnOf(state), clock });
    const answer = find(root, ".answer");
    // happy-dom lays nothing out: a box of 100 px over 400 px of text.
    const at = (top: number) => {
      Object.defineProperties(answer, {
        scrollHeight: { value: 400, configurable: true },
        clientHeight: { value: 100, configurable: true },
        scrollTop: { value: top, configurable: true, writable: true },
      });
      answer.dispatchEvent(new Event("scroll"));
      flushSync();
    };
    at(300);
    expect([answer.classList.contains("scrolled"), answer.classList.contains("below")]).toEqual([true, false]);
    at(150);
    expect([answer.classList.contains("scrolled"), answer.classList.contains("below")]).toEqual([true, true]);
    at(0);
    expect([answer.classList.contains("scrolled"), answer.classList.contains("below")]).toEqual([false, true]);
  });

  it("follows the words received, not the words shown yet", async () => {
    // 2.6 s into `long_answer`: past the mockup's two lines received, fewer
    // shown, 90 ms apart from 1.2 s.
    const { state, clock } = await replay("long_answer", 2_600);
    const root = render(Answer, { turn: turnOf(state), clock });
    expect(answerText(root).length).toBeLessThan(FULL_SIZE_CHARS);
    expect(answerSize(turnOf(state).answer.words)).toBe("compact");
    expect(find(root, ".answer").classList.contains("compact")).toBe(true);
  });

  it("follows the last line as words arrive, and stops following once the user scrolls up", async () => {
    const events = await loadFixture("long_request");
    if (events === null) throw new Error("no fixture long_request");
    const state = liveState();
    const start = events.findIndex((e) => e.event.type === "turn.started");
    for (const e of events.slice(0, start + 3)) apply(state, e);
    // A stopped clock past every word: each is shown as it arrives.
    const root = render(Answer, { turn: turnOf(state), clock: { now: () => 1e15 } });
    const answer = find(root, ".answer");
    // happy-dom lays nothing out: a box of 100 px over text 20 px per word.
    const asked: ScrollToOptions[] = [];
    Object.defineProperties(answer, {
      scrollHeight: { get: () => 20 * turnOf(state).answer.words.length, configurable: true },
      clientHeight: { value: 100, configurable: true },
      scrollTo: {
        value: (options: ScrollToOptions) => {
          asked.push(options);
          answer.scrollTop = options.top ?? 0;
          answer.dispatchEvent(new Event("scroll"));
        },
        configurable: true,
      },
    });
    // The next deltas, as the core sends them.
    let next = start + 3;
    const more = (n: number) => {
      for (const e of events.slice(next, next + n)) {
        expect(e.event.type).toBe("turn.delta");
        apply(state, e);
      }
      next += n;
      flushSync();
    };
    more(10);
    const bottom = () => answer.scrollHeight - answer.clientHeight;
    expect(asked.at(-1)).toEqual({ top: bottom(), behavior: "smooth" });
    expect(answer.classList.contains("below")).toBe(false);

    // The user reads back up: words keep coming, the box stays put.
    answer.scrollTop = 20;
    answer.dispatchEvent(new Event("scroll"));
    flushSync();
    const count = asked.length;
    more(10);
    expect(asked).toHaveLength(count);
    expect(answer.scrollTop).toBe(20);
    expect(answer.classList.contains("below")).toBe(true);

    // Back at the bottom: it follows again.
    answer.scrollTop = bottom();
    answer.dispatchEvent(new Event("scroll"));
    flushSync();
    more(10);
    expect(asked.at(-1)).toEqual({ top: bottom(), behavior: "smooth" });
  });

  it("stops following an answer that left the page", async () => {
    const { state, clock } = await replay("answer_stream", 10_000);
    const props = liveProps<{ turn: TurnView | null; clock: Clock }>({ turn: turnOf(state), clock });
    const root = render(Answer, props);
    expect(root.querySelector(".answer")).not.toBeNull();
    // A new turn, over before any word: no answer, no caret, no ending.
    props.turn = { ...turnOf(state), text: "" };
    expect(() => flushSync()).not.toThrow();
    props.turn = null;
    expect(() => flushSync()).not.toThrow();
  });

  it("gives a long request a box of its own, above the answer's", async () => {
    const { state, clock } = await replay("long_request", 4_000);
    const root = render(Answer, { turn: turnOf(state), clock });
    const request = find(root, ".request");
    expect(request.getAttribute("role")).toBe("region");
    expect(request.getAttribute("aria-label")).toBe("Ta demande");
    expect(request.textContent).toMatch(/^« Bon alors écoute, .* cet après-midi \? »$/);
    expect(request.parentElement?.nextElementSibling).toBe(find(root, ".answer").parentElement);
    // Each box's own frame draws its keyboard focus (`style.test.ts`).
    expect(request.parentElement?.classList).toContain("frame");
    expect(find(root, ".answer").parentElement?.classList).toContain("frame");
    expect(request.contains(find(root, ".answer"))).toBe(false);
  });

  it("shows the partial text in the request box before any turn exists", () => {
    const root = render(Answer, { turn: null, clock: { now: () => 0 }, partial: "bonjour" });
    expect(find(root, ".request").textContent).toBe("« bonjour… »");
    expect(find(root, ".partial")).not.toBeNull();
    expect(root.querySelector(".answer")).toBeNull();
    expect(root.querySelector("[aria-live]")).toBeNull();
  });

  it("hides a finished answer while the partial lasts and brings it back when cleared", () => {
    const state = stateWith("Une réponse.");
    apply(state, {
      seq: 3,
      tsMs: 2,
      turnId: "t",
      event: {
        type: "turn.ended",
        status: "done",
        latency: { firstTokenMs: null, firstWordMs: null, totalMs: 0 },
        error: null,
      },
    });
    const props = liveProps<{ turn: TurnView | null; clock: Clock; partial: string }>({
      turn: state.turn,
      clock: { now: () => 0 },
      partial: "bonjour",
    });
    const root = render(Answer, props);
    expect(find(root, ".request").textContent).toBe("« bonjour… »");
    expect(root.querySelector(".answer")).toBeNull();
    props.partial = "";
    flushSync();
    expect(find(root, ".request").textContent).toBe("« ? »");
    expect(find(root, ".answer")).not.toBeNull();
  });

  it("shows the names of the files with their own request, never with the one being spoken", () => {
    const { turn } = stateWith("Une réponse.");
    if (turn === null) throw new Error("no turn");
    const props = liveProps<{ turn: TurnView | null; clock: Clock; partial: string }>({
      turn: { ...turn, input: { source: "text", text: "", attachments: ["/notes/cours.pdf"] } },
      clock: { now: () => 0 },
      partial: "",
    });
    const root = render(Answer, props);
    expect(find(root, ".request").textContent).toContain("cours.pdf");
    props.partial = "bonjour";
    flushSync();
    expect(find(root, ".request").textContent).toBe("« bonjour… »");
  });

  it("keeps a running answer while the request line changes, then replaces it in place", () => {
    const state = stateWith("Une réponse.");
    const props = liveProps<{
      turn: TurnView | null;
      clock: Clock;
      partial: string;
      reducedMotion: boolean;
    }>({
      turn: state.turn,
      clock: { now: () => 0 },
      partial: "bonjour",
      reducedMotion: true,
    });
    const root = render(Answer, props);
    expect(find(root, ".request").textContent).toBe("« bonjour… »");
    expect(find(root, ".answer")).not.toBeNull();
    const request = find(root, ".request");
    props.partial = "";
    props.turn = { ...turnOf(state), input: { source: "voice", text: "bonjour toi", lang: "fr" } };
    flushSync();
    expect(find(root, ".request")).toBe(request);
    expect(request.textContent).toBe("« bonjour toi »");
  });

  it("shows Markdown as plain text without its marks, and HTML never as markup", () => {
    const turn = turnOf(stateWith("**gras** <b>x</b>"));
    const root = render(Answer, { turn, clock: { now: () => 1e9 } });
    expect(root.querySelector("b, strong")).toBeNull();
    // The emphasis marks are hidden (JAR-317); the HTML stays text.
    expect(answerText(root)).toBe("gras <b>x</b>");
  });
});

function stateWith(text: string): HudState {
  const state = initialState();
  apply(state, { seq: 1, tsMs: 0, turnId: "t", event: { type: "turn.started", lang: "fr", input: { source: "text", text: "?" } } });
  apply(state, { seq: 2, tsMs: 1, turnId: "t", event: { type: "turn.delta", text } });
  return state;
}

function key(target: EventTarget, init: KeyboardEventInit): KeyboardEvent {
  const event = new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init });
  target.dispatchEvent(event);
  flushSync();
  return event;
}

describe("the entry", () => {
  function entry(over: Partial<ComponentProps<typeof Composer>> = {}, answer?: CommandOutcome) {
    const sent: Command[] = [];
    const send = vi.fn<Send>(async (command) => {
      sent.push(command);
      return answer ?? { status: "turn_started", turnId: "t2" };
    });
    const props = liveProps<ComponentProps<typeof Composer>>({
      turn: null,
      send,
      ready: true,
      speaking: false,
      listening: false,
      mode: "listen",
      voice: { state: "ready" },
      hold: pushToTalk(send),
      ...over,
    });
    const root = render(Composer, props);
    const field = () => find<HTMLInputElement>(root, "input");
    const primary = () => find<HTMLButtonElement>(root, "button.primary");
    const write = (text: string) => {
      field().value = text;
      field().dispatchEvent(new Event("input", { bubbles: true }));
      flushSync();
    };
    const label = () => primary().getAttribute("aria-label");
    return { root, sent, send, props, field, primary, write, label };
  }

  const enter = (target: Element) => key(target, { key: "Enter" });

  it("is always there, and takes a character typed in the window", async () => {
    const { field, sent } = entry();
    key(document.body, { key: "Q" });
    await tick();
    expect(field().value).toBe("Q");
    // The focus follows the character, once the field holds it.
    await vi.waitFor(() => expect(document.activeElement).toBe(field()));
    enter(field());
    await vi.waitFor(() => expect(field().value).toBe(""));
    expect(sent).toEqual([{ type: "turn.submit", text: "Q", attachments: null }]);
  });

  it("takes neither a shortcut nor Space", () => {
    const { field } = entry();
    key(document.body, { key: "k", ctrlKey: true });
    key(document.body, { key: " " });
    expect(field().value).toBe("");
  });

  it("leaves the field on Escape without letting the window reduce", async () => {
    const { field, write } = entry();
    field().focus();
    write("a");
    const escape = key(field(), { key: "Escape" });
    expect(escape.defaultPrevented).toBe(true);
    expect(document.activeElement).not.toBe(field());
    expect(field().value).toBe("a");
  });

  it("talks at rest, sends what waits, and stops an answer, from one button", async () => {
    const { sent, props, primary, write, label } = entry();
    const button = primary();
    expect(label()).toBe("Parler");
    button.click();
    flushSync();
    await vi.waitFor(() => expect(button.hasAttribute("aria-disabled")).toBe(false));
    write("Bonjour");
    expect(label()).toBe("Envoyer");
    button.click();
    await vi.waitFor(() => expect(label()).toBe("Parler"));
    props.speaking = true;
    flushSync();
    expect(label()).toBe("Arrêter");
    button.click();
    await vi.waitFor(() => expect(button.hasAttribute("aria-disabled")).toBe(false));
    expect(primary()).toBe(button);
    expect(sent).toEqual([
      { type: "listen.wake" },
      { type: "turn.submit", text: "Bonjour", attachments: null },
      { type: "conversation.suspend" },
    ]);
  });

  it("stops listening when there is no answer to cut", async () => {
    const { sent, primary, label } = entry({ listening: true });
    expect(label()).toBe("Arrêter l'écoute");
    primary().click();
    await vi.waitFor(() => expect(sent).toEqual([{ type: "conversation.suspend" }]));
  });

  it("does not stop the answer with a press that began on « Envoyer »", () => {
    const { sent, props, primary, write } = entry();
    write("Bonjour");
    primary().dispatchEvent(new PointerEvent("pointerdown", { button: 0, bubbles: true }));
    props.speaking = true;
    flushSync();
    primary().click();
    // The second click of a double click neither.
    primary().dispatchEvent(new MouseEvent("click", { bubbles: true, detail: 2 }));
    expect(sent).toEqual([]);
  });

  it("says why nobody would hear, on the button and on the line", () => {
    for (const [over, why, line] of [
      [{ ready: false }, "Le modèle n'est pas prêt", "Le modèle n'est pas prêt"],
      [{ mode: "muted" }, "Micro coupé", "Écris à Jarvis"],
      [{ voice: null }, "La voix démarre", "Écris à Jarvis"],
      [{ voice: { state: "no_device" } }, "Aucun micro", "Aucun micro : écris à Jarvis"],
      [{ voice: { state: "failed", reason: "x" } }, "Voix indisponible", "Voix indisponible : écris à Jarvis"],
    ] as const) {
      const { sent, field, primary, label } = entry(over);
      expect(label()).toBe(why);
      expect(primary().getAttribute("aria-disabled")).toBe("true");
      expect(primary().disabled).toBe(false);
      expect(field().placeholder).toBe(line);
      primary().click();
      expect(sent).toEqual([]);
      document.body.innerHTML = "";
    }
  });

  it("is read-only and sends nothing while the model cannot answer", () => {
    const { field, write, sent } = entry({ ready: false });
    key(document.body, { key: "Q" });
    expect(field().value).toBe("");
    expect(field().readOnly).toBe(true);
    write("a");
    enter(field());
    expect(sent).toEqual([]);
  });

  it("shows the core's refusal and keeps the text", async () => {
    for (const [code, said] of [
      ["model_unavailable", "Le modèle n'est pas prêt : réessaie dans un instant."],
      ["update_installing", "Jarvis se met à jour : réessaie dans un instant."],
    ] as const) {
      const { root, field, write } = entry({}, { status: "rejected", error: { code } });
      write("a");
      enter(field());
      await vi.waitFor(() => expect(root.querySelector("[role=alert]")?.textContent).toBe(said));
      expect(field().value).toBe("a");
      document.body.innerHTML = "";
    }
  });

  it("puts a refusal away on Escape, and on a click elsewhere with nothing to send", async () => {
    const refused = { status: "rejected", error: { code: "model_unavailable" } } as const;
    const { root, field, primary, write } = entry({}, refused);
    const alert = () => root.querySelector("[role=alert]");
    const elsewhere = () => {
      document.body.click();
      flushSync();
    };
    write("a");
    enter(field());
    await vi.waitFor(() => expect(alert()).not.toBeNull());
    // The text still waits: its refusal stays with it.
    elsewhere();
    expect(alert()).not.toBeNull();
    key(field(), { key: "Escape" });
    flushSync();
    expect(alert()).toBeNull();
    expect(field().value).toBe("a");
    write("");
    primary().click();
    await vi.waitFor(() => expect(alert()).not.toBeNull());
    elsewhere();
    expect(alert()).toBeNull();
  });

  it("marks the button pending with aria-disabled, and sends once", async () => {
    let answer: (outcome: CommandOutcome) => void = () => {};
    const sent: Command[] = [];
    const send: Send = (command) =>
      new Promise<CommandOutcome>((resolve) => {
        sent.push(command);
        answer = resolve;
      });
    const { field, primary, write } = entry({ send });
    write("a");
    enter(field());
    expect(primary().getAttribute("aria-disabled")).toBe("true");
    expect(primary().disabled).toBe(false);
    enter(field());
    expect(sent).toHaveLength(1);
    answer({ status: "turn_started", turnId: "t2" });
    await vi.waitFor(() => expect(field().value).toBe(""));
  });

  it("says why when Jarvis could not be reached", async () => {
    const send: Send = async () => {
      throw new Error("out of reach");
    };
    for (const [over, said] of [
      [{ speaking: true }, "Jarvis ne répond pas : la demande n'est pas partie."],
      [{}, "Jarvis ne répond pas : l'écoute n'a pas démarré."],
    ] as const) {
      const { root, primary } = entry({ send, ...over });
      primary().click();
      await vi.waitFor(() => expect(root.querySelector("[role=alert]")?.textContent).toBe(said));
      document.body.innerHTML = "";
    }
  });

  it("offers no « Arrêter » once the turn ended", async () => {
    const { state } = await replay("typed_stop", 10_000);
    expect(entry({ turn: turnOf(state) }).label()).toBe("Parler");
  });

  it("shows in the minimal view only while it holds something or can stop", async () => {
    const { root, props } = entry({ minimal: true });
    const hidden = () => find(root, ".composer").classList.contains("hidden");
    expect(hidden()).toBe(true);
    props.speaking = true;
    flushSync();
    expect(hidden()).toBe(false);
    props.speaking = false;
    flushSync();
    key(document.body, { key: "a" });
    await tick();
    expect(hidden()).toBe(false);
  });

  it("keeps the minimal view's line while the focus moves from the field to its button", () => {
    const { root, field, primary } = entry({ minimal: true });
    const hidden = () => find(root, ".composer").classList.contains("hidden");
    field().focus();
    flushSync();
    expect(hidden()).toBe(false);
    // The line must still show before the button takes the focus.
    field().dispatchEvent(new FocusEvent("focusout", { bubbles: true, relatedTarget: primary() }));
    flushSync();
    expect(hidden()).toBe(false);
    field().dispatchEvent(new FocusEvent("focusout", { bubbles: true }));
    flushSync();
    expect(hidden()).toBe(true);
  });

  describe("held in push to talk", () => {
    const PRESSED: Command = { type: "voice.ptt", pressed: true };
    const RELEASED: Command = { type: "voice.ptt", pressed: false };
    const HINT = "Pour parler, maintiens Espace, Entrée ou le bouton de la souris enfoncé.";

    function held() {
      const shown = entry({ mode: "ptt" }, { status: "accepted" });
      const button = shown.primary();
      button.setPointerCapture = vi.fn();
      const down = (mouse = 0) =>
        button.dispatchEvent(new PointerEvent("pointerdown", { button: mouse, pointerId: 1, bubbles: true }));
      const hint = () => find(shown.root, '[role="status"]').textContent;
      return { ...shown, button, down, hint };
    }

    it("is released once, however the hold ends", () => {
      for (const end of ["pointerup", "pointercancel", "lostpointercapture", "blur"]) {
        const { button, down, sent, label } = held();
        expect(label()).toBe("Maintenir pour parler");
        down();
        expect(button.setPointerCapture).toHaveBeenCalledWith(1);
        button.dispatchEvent(new Event(end, { bubbles: true }));
        button.dispatchEvent(new Event("lostpointercapture", { bubbles: true }));
        expect(sent, end).toEqual([PRESSED, RELEASED]);
        document.body.innerHTML = "";
      }
    });

    it("is held from the keyboard too", () => {
      for (const pressed of [" ", "Enter"]) {
        const { button, sent, hint } = held();
        key(button, { key: pressed });
        key(button, { key: pressed, repeat: true });
        button.dispatchEvent(new KeyboardEvent("keyup", { key: pressed, bubbles: true }));
        expect(sent).toEqual([PRESSED, RELEASED]);
        expect(hint()).toBe("");
        document.body.innerHTML = "";
      }
    });

    it("is released when the microphone is cut under the hold", () => {
      const { button, props, sent } = held();
      key(button, { key: "Enter" });
      props.mode = "muted";
      flushSync();
      expect(sent).toEqual([PRESSED, RELEASED]);
    });

    it("sends on a bare click after a key held to talk", async () => {
      const { button, props, sent, write } = held();
      key(button, { key: " " });
      button.dispatchEvent(new KeyboardEvent("keyup", { key: " ", bubbles: true }));
      props.mode = "listen";
      write("Bonjour");
      // A screen reader clicks with no key nor pointer down first.
      button.click();
      await vi.waitFor(() =>
        expect(sent).toEqual([PRESSED, RELEASED, { type: "turn.submit", text: "Bonjour", attachments: null }]),
      );
    });

    it("ignores the other buttons of the mouse", () => {
      const { down, sent } = held();
      down(2);
      expect(sent).toEqual([]);
    });

    it("explains how to hold when a click comes without a held press", () => {
      const { button, hint } = held();
      expect(hint()).toBe("");
      button.click();
      flushSync();
      expect(hint()).toBe(HINT);
    });
  });
});

describe("canAnswer", () => {
  it("lets a request through only when the model is ready or degraded, as the core", () => {
    expect(canAnswer({ state: "ready" })).toBe(true);
    expect(canAnswer({ state: "degraded", reason: "slow" })).toBe(true);
    expect(canAnswer(null)).toBe(true);
    expect(canAnswer({ state: "starting" })).toBe(false);
    expect(canAnswer({ state: "stopped" })).toBe(false);
    expect(canAnswer({ state: "down", reason: "crashed" })).toBe(false);
    expect(canAnswer({ state: "downloading", file: "m.gguf", doneBytes: 1, totalBytes: 2 })).toBe(false);
  });
});
