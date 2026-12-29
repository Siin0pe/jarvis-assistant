// Starts each built plugin as Jarvis does (MCP over stdio) and writes the
// tools it lists, as the model is offered them, to tools.json.
// Usage: node dump-tools.mjs <repo>
import { spawn } from "node:child_process";
import { writeFileSync } from "node:fs";
import { createInterface } from "node:readline";

const repo = process.argv[2];
const plugins = ["files", "music", "notes", "office", "reminders", "screen", "study", "system", "websearch", "writing"];

function listTools(bin) {
  return new Promise((resolve, reject) => {
    const child = spawn(bin, [], { stdio: ["pipe", "pipe", "ignore"] });
    const lines = createInterface({ input: child.stdout });
    const send = (message) => child.stdin.write(`${JSON.stringify(message)}\n`);
    const timer = setTimeout(() => {
      child.kill();
      reject(new Error(`${bin}: no answer`));
    }, 15000);
    lines.on("line", (line) => {
      const message = JSON.parse(line);
      if (message.id === 1) {
        send({ jsonrpc: "2.0", method: "notifications/initialized" });
        send({ jsonrpc: "2.0", id: 2, method: "tools/list", params: {} });
      } else if (message.id === 2) {
        clearTimeout(timer);
        child.kill();
        resolve(message.result.tools);
      }
    });
    send({
      jsonrpc: "2.0",
      id: 1,
      method: "initialize",
      params: { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "s1-bench", version: "0" } },
    });
  });
}

const all = {};
for (const plugin of plugins) {
  const tools = await listTools(`${repo}/target/debug/jarvis-${plugin}.exe`);
  all[plugin] = tools.map((tool) => ({ name: tool.name, description: tool.description, parameters: tool.inputSchema }));
  console.log(`${plugin}: ${tools.map((tool) => tool.name).join(", ")}`);
}
writeFileSync(new URL("./tools.json", import.meta.url), JSON.stringify(all, null, 2));
