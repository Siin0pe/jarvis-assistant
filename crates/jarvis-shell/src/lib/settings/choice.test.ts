// @vitest-environment happy-dom
// A choice of the core's settings: close changes applied in turn at the
// revision each one made, and busy held until the settings are read again.
import { flushSync } from "svelte";
import { expect, it } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { CoreSettings } from "../protocol/CoreSettings";
import { setLanguage } from "../language.svelte";
import type { FunctionBar } from "../protocol/FunctionBar";
import { settings } from "../stores/test/settings";
import { texts } from "../texts";
import { SettingChoice } from "./choice.svelte";

async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

it("applies two close changes in turn, at the revision each one made", async () => {
  let held: CoreSettings = settings({ revision: 4 });
  const sent: Command[] = [];
  const send: Send = async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    if (command.type === "settings.get") return { status: "settings", settings: held };
    if (command.type === "settings.update") {
      if (command.settings.revision !== held.revision) {
        return { status: "rejected", error: { code: "conflict", current: held.revision } };
      }
      held = { ...command.settings, revision: held.revision + 1 };
      return { status: "accepted" };
    }
    return { status: "rejected", error: { code: "unavailable", command: command.type } };
  };
  const choice = new SettingChoice<"functionBar", FunctionBar>(
    send,
    () => null,
    (shown, side) => ({ ...shown, functionBar: side }),
    { conflict: "changed", other: "refused", unreachable: "unreachable" },
  );
  await choice.load();
  expect(choice.shown?.functionBar).toBe("left");

  const first = choice.choose("functionBar", "right");
  const second = choice.choose("functionBar", "top");
  expect(choice.busy).toBe(true);
  await Promise.all([first, second]);
  await settle();

  const updates = sent.filter((c): c is Extract<Command, { type: "settings.update" }> => c.type === "settings.update");
  expect(updates.map((u) => u.settings.revision)).toEqual([4, 5]);
  expect(updates.map((u) => u.settings.functionBar)).toEqual(["right", "top"]);
  expect(held.functionBar).toBe("top");
  expect(choice.shown?.functionBar).toBe("top");
  expect(choice.problem).toBeNull();
  expect(choice.busy).toBe(false);
});

it("keeps a refusal shown while the change queued behind it is taken", async () => {
  let updates = 0;
  const send: Send = async (command: Command): Promise<CommandOutcome> => {
    if (command.type === "settings.get") return { status: "settings", settings: settings({ revision: 4 }) };
    updates += 1;
    return updates === 1 ? { status: "rejected", error: { code: "invalid_argument", reason: "x" } } : { status: "accepted" };
  };
  const choice = new SettingChoice<"functionBar", FunctionBar>(
    send,
    () => null,
    (shown, side) => ({ ...shown, functionBar: side }),
    { conflict: "changed", other: "refused", unreachable: "unreachable" },
  );
  await choice.load();

  await Promise.all([choice.choose("functionBar", "right"), choice.choose("functionBar", "top")]);
  expect(choice.problem).toEqual({ field: "functionBar", text: "refused" });

  await choice.choose("functionBar", "left");
  expect(choice.problem).toBeNull();
});

it("releases busy only once the settings are read again after an accepted change", async () => {
  const first = settings({ revision: 4 });
  let reads = 0;
  let release: (outcome: CommandOutcome) => void = () => {};
  const readAgain = new Promise<CommandOutcome>((resolve) => (release = resolve));
  const send: Send = async (command: Command): Promise<CommandOutcome> => {
    if (command.type === "settings.get") {
      reads += 1;
      return reads === 1 ? { status: "settings", settings: first } : readAgain;
    }
    if (command.type === "settings.update") return { status: "accepted" };
    return { status: "rejected", error: { code: "unavailable", command: command.type } };
  };
  const choice = new SettingChoice<"functionBar", FunctionBar>(
    send,
    () => null,
    (shown, side) => ({ ...shown, functionBar: side }),
    { conflict: "changed", other: "refused", unreachable: "unreachable" },
  );
  await choice.load();

  const change = choice.choose("functionBar", "right");
  await settle();
  expect(choice.busy).toBe(true);

  release({ status: "settings", settings: { ...first, revision: 5, functionBar: "right" } });
  await change;
  expect(choice.busy).toBe(false);
  expect(choice.shown?.functionBar).toBe("right");
});

it("reads a refusal in the current language and drops it on clearProblem", async () => {
  const send: Send = async (command: Command): Promise<CommandOutcome> => {
    if (command.type === "settings.get") return { status: "settings", settings: settings({ revision: 4 }) };
    if (command.type === "settings.update") {
      return { status: "rejected", error: { code: "invalid_argument", reason: "x" } };
    }
    return { status: "rejected", error: { code: "unavailable", command: command.type } };
  };
  const choice = new SettingChoice<"functionBar", FunctionBar>(
    send,
    () => null,
    (shown, side) => ({ ...shown, functionBar: side }),
    texts.display.refused,
  );
  await choice.load();
  await choice.choose("functionBar", "right");
  const french = texts.display.refused.other;
  expect(choice.problem).toEqual({ field: "functionBar", text: french });

  try {
    setLanguage("en");
    flushSync();
    expect(choice.problem).toEqual({ field: "functionBar", text: texts.display.refused.other });
    expect(choice.problem?.text).not.toBe(french);
  } finally {
    setLanguage("fr");
  }

  choice.clearProblem();
  expect(choice.problem).toBeNull();
});
