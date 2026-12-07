// `npm run screens:publish -- JAR-N` (JAR-134): lists the images of the last
// `npm run screens` that go to a Linear ticket, with what the Linear
// connector's `prepare_file_upload` asks for each (file, content type, exact
// size in bytes). The upload itself is the agent's: see `docs/setup.md`.

import { readFile, stat } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const out = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../screens");
const ticket = process.argv[2];
if (ticket === undefined || !/^JAR-\d+$/.test(ticket)) {
  console.error("usage: npm run screens:publish -- JAR-N");
  process.exit(2);
}

/** @type {{ name: string, files: string[], tickets: string[] }[]} */
const manifest = JSON.parse(await readFile(path.join(out, "manifest.json"), "utf8"));
const files = manifest.filter((entry) => entry.tickets.includes(ticket)).flatMap((entry) => entry.files);
if (files.length === 0) {
  console.error(`no screen of the last run goes to ${ticket}: add it to the entry's tickets in bench/screens.list.mjs`);
  process.exit(1);
}
for (const file of files) {
  const { size } = await stat(path.join(out, file));
  const type = file.endsWith(".gif") ? "image/gif" : "image/png";
  console.log(`${path.join(out, file)}\t${type}\t${size}`);
}
