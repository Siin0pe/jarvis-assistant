// @vitest-environment happy-dom
// « Carte graphique » against a fake core: the core's choice selected,
// another one sent in its own field, and arrow keys that send nothing until
// Enter. Refusals are in `ScreenReadingRow.test.ts`.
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

function list(root: HTMLElement): HTMLSelectElement {
  const found = root.querySelector("select");
  if (found === null) throw new Error("no list");
  return found;
}

function pick(select: HTMLSelectElement, value: string): void {
  select.value = value;
  select.dispatchEvent(new Event("change", { bubbles: true }));
  flushSync();
}

async function mounted(): Promise<{ root: HTMLElement; sent: Command[]; read: ReturnType<typeof settings> }> {
  const read = settings({ revision: 4, graphics: "vulkan" });
  const sent: Command[] = [];
  const send = async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    return command.type === "settings.get" ? { status: "settings", settings: read } : { status: "accepted" };
  };
  const root = render(GraphicsRow, { settings: null, send });
  await settle();
  return { root, sent, read };
}

it("selects the core's choice and sends another one in its own field", async () => {
  const { root, sent, read } = await mounted();
  const select = list(root);
  expect([...select.options].map((option) => option.value)).toEqual(["automatic", "cuda", "vulkan", "processor"]);
  expect(select.value).toBe("vulkan");
  expect(root.textContent).toContain(texts.graphics.title);

  pick(select, "processor");
  await settle();
  expect(sent).toContainEqual({ type: "settings.update", settings: { ...read, graphics: "processor" } });
});

it("moves the choice with the arrow keys without sending it, and applies it with Enter", async () => {
  const { root, sent, read } = await mounted();
  const select = list(root);

  select.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
  pick(select, "processor");
  await settle();
  expect(sent.filter((c) => c.type === "settings.update")).toHaveLength(0);
  expect(root.textContent).toContain(texts.graphics.apply);

  select.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
  await settle();
  expect(sent).toContainEqual({ type: "settings.update", settings: { ...read, graphics: "processor" } });
});
