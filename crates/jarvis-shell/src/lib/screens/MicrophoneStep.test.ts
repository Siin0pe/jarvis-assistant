// @vitest-environment happy-dom
// The journey's microphone step: the system's microphones, the
// choice recorded by the core, the level in real time, one « Jarvis » heard,
// and the wait that offers to retry or pass.
import { flushSync, mount, unmount } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { ModelInstall } from "../protocol/ModelInstall";
import type { ModelItemStatus } from "../protocol/ModelItemStatus";
import type { WakeSource } from "../protocol/WakeSource";
import { settings } from "../stores/test/settings";
import type { Since } from "../stores/hud";
import { texts } from "../texts";
import { find, render } from "../ui/test/mount";
import MicrophoneFixture from "./test/MicrophoneFixture.svelte";

const SETTINGS = settings({ revision: 4 });

const DEVICES: CommandOutcome = {
  status: "audio_devices",
  devices: [
    { id: "mic-a", name: "Micro interne", isDefault: true, processed: false },
    { id: "mic-b", name: "Casque USB", isDefault: false, processed: false },
  ],
};

const WAKE: Since<WakeSource> = { value: "wake_word", sinceMs: 5 };

/**
 * A core that reads `SETTINGS` and `DEVICES`, applies an accepted
 * `settings.update` and raises the revision, as the core does.
 * `devices` can be replaced between calls, as a microphone plugged in.
 */
function core(): { send: Send; sent: Command[]; setDevices: (answer: CommandOutcome) => void } {
  const sent: Command[] = [];
  let settings = SETTINGS;
  let devices: CommandOutcome = DEVICES;
  const send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    if (command.type === "settings.get") return { status: "settings", settings };
    if (command.type === "audio.devices") return devices;
    if (command.type === "settings.update") {
      if (command.settings.revision !== settings.revision) {
        return { status: "rejected", error: { code: "conflict", current: settings.revision } };
      }
      settings = { ...command.settings, revision: settings.revision + 1 };
      return { status: "accepted" };
    }
    return { status: "accepted" };
  });
  return { send, sent, setDevices: (answer) => (devices = answer) };
}

async function settle(): Promise<void> {
  await new Promise((done) => setTimeout(done, 0));
  flushSync();
}

/** Settles the load's promises while the fake timers hold the step's wait. */
async function settleFake(): Promise<void> {
  await vi.advanceTimersByTimeAsync(0);
  flushSync();
}

/** `models.state` with the speech detector ready and the recognizer in `status`. */
function listening(status: ModelItemStatus): ModelInstall {
  const item = (modelId: string, state: ModelItemStatus) => ({
    modelId,
    part: "listening" as const,
    lang: null,
    status: state,
    doneBytes: 0,
    totalBytes: 1,
  });
  return {
    phase: "running",
    items: [item("silero-vad-v6", { state: "ready" }), item("nemotron", status)],
    doneBytes: 0,
    totalBytes: 2,
    remainingMs: null,
    error: null,
  };
}

function buttonText(root: HTMLElement): string[] {
  return [...root.querySelectorAll("button")].map((one) => one.textContent?.trim() ?? "");
}

function click(root: HTMLElement, label: string): void {
  const found = [...root.querySelectorAll("button")].find((one) => one.textContent?.trim() === label);
  if (!found) throw new Error(`nothing says ${label}`);
  found.click();
}

afterEach(() => {
  vi.useRealTimers();
});

describe("the microphone step", () => {
  it("lists the system's microphones, the default first, and the system default preselected", async () => {
    const { send } = core();
    const root = render(MicrophoneFixture, { send });
    await settle();

    const select = find<HTMLSelectElement>(root, 'select[name="journey-microphone"]');
    expect([...select.options].map((one) => one.textContent)).toEqual([
      "Micro du système",
      "Micro interne (par défaut)",
      "Casque USB",
    ]);
    // The device the system says is its default, while the settings follow it.
    expect(select.value).toBe("mic-a");
    expect(select.disabled).toBe(false);
    expect(root.textContent).toContain(texts.journey.microphone.waiting);
  });

  it("says a processed microphone is heard badly and takes the direct one in one click", async () => {
    const { send, sent, setDevices } = core();
    setDevices({
      status: "audio_devices",
      devices: [
        { id: "mic-nb", name: "Microphone (NVIDIA Broadcast)", isDefault: true, processed: true },
        { id: "mic-a", name: "Micro interne", isDefault: false, processed: false },
      ],
    });
    const root = render(MicrophoneFixture, { send });
    await settle();

    expect(root.textContent).toContain(texts.voice.processed);
    click(root, "Utiliser Micro interne");
    await settle();

    expect(sent.filter((command) => command.type === "settings.update")).toEqual([
      { type: "settings.update", settings: { ...SETTINGS, inputDevice: "mic-a" } },
    ]);
    expect(find<HTMLSelectElement>(root, 'select[name="journey-microphone"]').value).toBe("mic-a");
    expect(root.textContent).not.toContain(texts.voice.processed);
  });

  it("follows the system default again when its entry is chosen", async () => {
    const { send, sent } = core();
    const root = render(MicrophoneFixture, { send });
    await settle();

    const select = find<HTMLSelectElement>(root, 'select[name="journey-microphone"]');
    select.value = "";
    select.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();

    expect(sent.filter((command) => command.type === "settings.update")).toEqual([
      { type: "settings.update", settings: { ...SETTINGS, inputDevice: null } },
    ]);
  });

  it("records the chosen microphone through settings.update, and shows it back", async () => {
    const { send, sent } = core();
    const root = render(MicrophoneFixture, { send });
    await settle();

    const select = find<HTMLSelectElement>(root, 'select[name="journey-microphone"]');
    select.value = "mic-b";
    select.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();

    expect(sent.filter((command) => command.type === "settings.update")).toEqual([
      { type: "settings.update", settings: { ...SETTINGS, inputDevice: "mic-b" } },
    ]);
    expect(find<HTMLSelectElement>(root, 'select[name="journey-microphone"]').value).toBe("mic-b");
  });

  it("says what to do when the system lists no microphone, and reads the list again", async () => {
    const { send, setDevices } = core();
    setDevices({ status: "audio_devices", devices: [] });
    const root = render(MicrophoneFixture, { send });
    await settle();

    expect(find(root, '[role="alert"]').textContent).toBe(texts.journey.microphone.noMicrophone);
    expect(find<HTMLSelectElement>(root, 'select[name="journey-microphone"]').disabled).toBe(true);

    setDevices(DEVICES);
    click(root, texts.journey.microphone.retry);
    await settle();
    expect(find<HTMLSelectElement>(root, 'select[name="journey-microphone"]').disabled).toBe(false);
    expect(root.textContent).not.toContain(texts.journey.microphone.noMicrophone);
  });

  it("says why the microphones could not be read", async () => {
    const { send } = core();
    const refused: Send = async (command) =>
      command.type === "audio.devices"
        ? { status: "rejected", error: { code: "unavailable", command: "audio.devices" } }
        : send(command);
    const root = render(MicrophoneFixture, { send: refused });
    await settle();

    expect(find(root, '[role="alert"]').textContent).toBe(texts.journey.microphone.devicesFailed);
  });

  it("lays its settings out one under the other, each with its label above: microphone, level, recognition", async () => {
    const { send } = core();
    const root = render(MicrophoneFixture, { send });
    await settle();

    const fields = [...root.querySelectorAll(".step > .field")];
    expect(fields.map((field) => field.querySelector("label, .label, .title")?.textContent?.trim())).toEqual([
      texts.journey.microphone.choose,
      texts.journey.microphone.level,
      texts.recognition.label,
    ]);
    expect(fields[2]?.querySelector(".field > label")).not.toBeNull();
  });

  it("draws the level the core measures, clamped to 0 to 100", async () => {
    const { send } = core();
    const target = document.createElement("div");
    document.body.append(target);
    const props = { send };
    const fixture = mount(MicrophoneFixture, { target, props });
    flushSync();
    await settle();

    const shown = fixture as unknown as { setLevel: (level: number) => void };
    shown.setLevel(42);
    flushSync();
    const meter = find(target, '[role="meter"]');
    expect(meter.getAttribute("aria-valuenow")).toBe("42");

    shown.setLevel(140);
    flushSync();
    expect(find(target, '[role="meter"]').getAttribute("aria-valuenow")).toBe("100");
    void unmount(fixture);
  });

  it("does not count a wake word that was there before the step opened", async () => {
    const { send } = core();
    const root = render(MicrophoneFixture, { send, woke: WAKE });
    await settle();

    expect(root.textContent).toContain(texts.journey.microphone.waiting);
    expect(root.textContent).not.toContain(texts.journey.microphone.heard);
  });

  it("says « entendu » when the wake word arrives, and does not time out after it", async () => {
    vi.useFakeTimers();
    const { send } = core();
    const target = document.createElement("div");
    document.body.append(target);
    const fixture = mount(MicrophoneFixture, { target, props: { send } });
    flushSync();
    await settleFake();
    expect(target.textContent).toContain(texts.journey.microphone.waiting);

    const shown = fixture as unknown as { wake: (next: Since<WakeSource>) => void };
    shown.wake(WAKE);
    flushSync();
    expect(target.textContent).toContain(texts.journey.microphone.heard);

    await vi.advanceTimersByTimeAsync(8000);
    flushSync();
    expect(target.textContent).not.toContain(texts.journey.microphone.timeout);
    expect(target.textContent).toContain(texts.journey.microphone.heard);
    void unmount(fixture);
  });

  it("counts the wake word only, never the shortcut, but a later wake word counts", async () => {
    vi.useFakeTimers();
    const { send } = core();
    const target = document.createElement("div");
    document.body.append(target);
    const fixture = mount(MicrophoneFixture, { target, props: { send } });
    flushSync();
    await settleFake();

    const shown = fixture as unknown as { wake: (next: Since<WakeSource>) => void };
    shown.wake({ value: "shortcut", sinceMs: 3 });
    flushSync();
    expect(target.textContent).toContain(texts.journey.microphone.waiting);

    shown.wake(WAKE);
    flushSync();
    expect(target.textContent).toContain(texts.journey.microphone.heard);
    void unmount(fixture);
  });

  it("waits for no « Jarvis » before the listening models are installed, then does", async () => {
    vi.useFakeTimers();
    const { send } = core();
    const target = document.createElement("div");
    document.body.append(target);
    const props = { send, install: listening({ state: "downloading" }) };
    const fixture = mount(MicrophoneFixture, { target, props });
    flushSync();
    await settleFake();
    expect(target.querySelector('[role="meter"]')).not.toBeNull();
    expect(target.textContent).not.toContain(texts.journey.microphone.waiting);
    await vi.advanceTimersByTimeAsync(8000);
    flushSync();
    expect(target.textContent).not.toContain(texts.journey.microphone.timeout);

    const shown = fixture as unknown as { setInstall: (next: ModelInstall) => void };
    shown.setInstall(listening({ state: "ready" }));
    flushSync();
    expect(target.textContent).toContain(texts.journey.microphone.waiting);
    await vi.advanceTimersByTimeAsync(8000);
    flushSync();
    expect(target.textContent).toContain(texts.journey.microphone.timeout);
    void unmount(fixture);
  });

  it("offers to retry or pass once the wait elapsed, and waits again on Réessayer", async () => {
    vi.useFakeTimers();
    const { send } = core();
    const root = render(MicrophoneFixture, { send });
    await settleFake();
    expect(root.textContent).not.toContain(texts.journey.microphone.timeout);

    await vi.advanceTimersByTimeAsync(8000);
    flushSync();
    expect(root.textContent).toContain(texts.journey.microphone.timeout);
    expect(buttonText(root)).toContain(texts.journey.microphone.retry);

    click(root, texts.journey.microphone.retry);
    flushSync();
    expect(root.textContent).not.toContain(texts.journey.microphone.timeout);

    await vi.advanceTimersByTimeAsync(8000);
    flushSync();
    expect(root.textContent).toContain(texts.journey.microphone.timeout);
  });

  it("keeps the focus in the step when Réessayer goes away", async () => {
    vi.useFakeTimers();
    const { send } = core();
    const root = render(MicrophoneFixture, { send });
    await settleFake();
    await vi.advanceTimersByTimeAsync(8000);
    flushSync();

    const retry = [...root.querySelectorAll("button")].find(
      (one) => one.textContent?.trim() === texts.journey.microphone.retry,
    );
    retry?.focus();
    click(root, texts.journey.microphone.retry);
    flushSync();

    expect(buttonText(root)).not.toContain(texts.journey.microphone.retry);
    expect(document.activeElement).toBe(find(root, ".step"));
  });

  it("asks for a new « Jarvis » when another microphone is chosen", async () => {
    const { send } = core();
    const target = document.createElement("div");
    document.body.append(target);
    const fixture = mount(MicrophoneFixture, { target, props: { send } });
    flushSync();
    await settle();
    const shown = fixture as unknown as { wake: (next: Since<WakeSource>) => void };
    shown.wake(WAKE);
    flushSync();
    expect(target.textContent).toContain(texts.journey.microphone.heard);

    const select = find<HTMLSelectElement>(target, 'select[name="journey-microphone"]');
    select.value = "mic-b";
    select.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();
    expect(target.textContent).toContain(texts.journey.microphone.waiting);
    expect(target.textContent).not.toContain(texts.journey.microphone.heard);
    void unmount(fixture);
  });
});
