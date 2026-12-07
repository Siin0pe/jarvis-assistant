import { describe, expect, it } from "vitest";

import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import { COMMAND, sender } from "./send";

describe("sender", () => {
  it("sends every command through the shell's one Tauri command", async () => {
    const calls: [string, { command: Command }][] = [];
    const answer: CommandOutcome = { status: "accepted" };
    const send = sender(async (name, args) => {
      calls.push([name, args]);
      return answer;
    });
    const command: Command = { type: "turn.submit", text: "Bonjour" };
    expect(await send(command)).toBe(answer);
    expect(calls).toEqual([[COMMAND, { command }]]);
    expect(COMMAND).toBe("command");
  });

  it("resolves with a refusal: the outcome says it, not the promise", async () => {
    const refused: CommandOutcome = {
      status: "rejected",
      error: { code: "unavailable", command: "memory.list" },
    };
    const send = sender(async () => refused);
    expect(await send({ type: "memory.list" })).toEqual(refused);
  });

  it("rejects when the command never reached a service", async () => {
    const send = sender(async () => {
      throw new Error("invalid args `command`");
    });
    await expect(send({ type: "status" })).rejects.toThrow("invalid args");
  });
});
