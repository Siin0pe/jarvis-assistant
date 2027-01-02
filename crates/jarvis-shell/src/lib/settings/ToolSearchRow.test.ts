// @vitest-environment happy-dom
// « Recherche des outils » against a fake core: the switch as the core says,
// a move sent in its own field, and a refused one put back.
import { flushSync } from "svelte";
import { expect, it } from "vitest";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import { settings } from "../stores/test/settings";
import { texts } from "../texts";
import { render } from "../ui/test/mount";
import ToolSearchRow from "./ToolSearchRow.svelte";

async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

async function mounted(update: CommandOutcome): Promise<{ root: HTMLElement; toggle: HTMLInputElement; sent: Command[]; read: ReturnType<typeof settings> }> {
  const read = settings({ revision: 4 });
  const sent: Command[] = [];
  const send = async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    return command.type === "settings.get" ? { status: "settings", settings: read } : update;
  };
  const root = render(ToolSearchRow, { settings: null, send });
  await settle();
  const toggle = root.querySelector<HTMLInputElement>('input[type="checkbox"]');
  if (toggle === null) throw new Error("no switch");
  return { root, toggle, sent, read };
}

it("is on as the core says, and turns off in its own field", async () => {
  const { root, toggle, sent, read } = await mounted({ status: "accepted" });
  expect(root.textContent).toContain(texts.toolSearch.title);
  expect(toggle.checked).toBe(true);

  toggle.click();
  await settle();
  expect(sent).toContainEqual({ type: "settings.update", settings: { ...read, toolSearch: false } });
  expect(toggle.checked).toBe(false);
});

it("goes back to the core's position after a refusal, and says so", async () => {
  const { root, toggle } = await mounted({ status: "rejected", error: { code: "conflict", current: 5 } });
  toggle.click();
  await settle();
  expect(toggle.checked).toBe(true);
  expect(root.textContent).toContain(texts.toolSearch.conflict);
});
