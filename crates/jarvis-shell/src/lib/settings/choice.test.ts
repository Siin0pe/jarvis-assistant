// @vitest-environment happy-dom
// A choice of the core's settings: two changes asked one right after the
// other are both applied, at the revision each one made.
import { flushSync } from "svelte";
import { expect, it } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { CoreSettings } from "../protocol/CoreSettings";
import type { FunctionBar } from "../protocol/FunctionBar";
import { settings } from "../stores/test/settings";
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
