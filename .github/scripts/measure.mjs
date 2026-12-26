// Temporary: compares the graphs read one at a time and in a pool.
import { createHash } from "node:crypto";
import { availableParallelism, freemem, totalmem } from "node:os";

import { inPool } from "./module-graph.mjs";

export async function measure(targets, graphOf) {
  const gib = (bytes) => (bytes / 2 ** 30).toFixed(2);
  console.log(`cores ${availableParallelism()}, memory ${gib(totalmem())} GiB, free ${gib(freemem())} GiB`);
  const hashes = [];
  for (const limit of [1, 2, 4]) {
    let lowest = freemem();
    const timer = setInterval(() => (lowest = Math.min(lowest, freemem())), 200);
    const start = Date.now();
    const graphs = await inPool(targets, graphOf, limit);
    clearInterval(timer);
    console.log(`limit ${limit}: ${Math.round((Date.now() - start) / 1000)} s, lowest free memory ${gib(lowest)} GiB`);
    hashes.push(
      graphs.map(({ stdout }) => {
        const lines = stdout.split("\n").sort();
        return `${createHash("sha256").update(lines.join("\n")).digest("hex").slice(0, 16)} (${lines.length} lines)`;
      }),
    );
  }
  targets.forEach((target, i) => console.log(`${target.name}: ${hashes.map((h) => h[i]).join(" | ")}`));
  const differing = targets.filter((_, i) => hashes.some((h) => h[i] !== hashes[0][i]));
  console.log(`graphs: ${targets.length} targets, ${differing.length} differ from the serial ones`);
}
