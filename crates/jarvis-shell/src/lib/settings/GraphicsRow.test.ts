// @vitest-environment happy-dom
// « Carte graphique » against a fake core: the core's choice checked, and
// another one sent in its own field. How a row behaves (arrow keys,
// refusals) is in `ScreenReadingRow.test.ts`.
import { flushSync } from "svelte";
import { expect, it } from "vitest";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import { settings } from "../stores/test/settings";
import { texts } from "../texts";
import { render } from "../ui/test/mount";
import GraphicsRow from "./GraphicsRow.svelte";

async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

it("checks the core's choice and sends another one in its own field", async () => {
  const read = settings({ revision: 4, graphics: "vulkan" });
  const sent: Command[] = [];
  const send = async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    return command.type === "settings.get" ? { status: "settings", settings: read } : { status: "accepted" };
  };
  const root = render(GraphicsRow, { settings: null, send });
  await settle();

  const radios = [...root.querySelectorAll<HTMLInputElement>("input[type=radio]")];
  expect(radios.map((radio) => [radio.value, radio.checked])).toEqual([
    ["automatic", false],
    ["cuda", false],
    ["vulkan", true],
    ["processor", false],
  ]);
  expect(root.textContent).toContain(texts.graphics.title);

  radios[3]?.click();
  await settle();
  expect(sent).toContainEqual({ type: "settings.update", settings: { ...read, graphics: "processor" } });
});
