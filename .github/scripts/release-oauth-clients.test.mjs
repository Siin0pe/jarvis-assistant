// The official OAuth clients the release compiles into Jarvis (ADR-0238).
// Jarvis ignores a list it cannot read, and the sign-in then fails at the
// user's: the workflow's text is checked here instead.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const read = (...path) => readFileSync(join(ROOT, ...path), "utf8");

test("the release compiles in the client each Google account is declared with", () => {
  const workflow = read(".github", "workflows", "release.yml");
  const written = workflow.match(/^\s*JARVIS_OFFICIAL_OAUTH_CLIENTS: '(.*)'\s*$/m);
  assert.ok(written, "release.yml: JARVIS_OFFICIAL_OAUTH_CLIENTS is missing");
  const clients = JSON.parse(written[1].replace(/\$\{\{ secrets\.(\w+) \}\}/g, "$${$1}"));

  const manifest = read("plugins", "google", "jarvis-plugin.toml");
  const declared = (key) => [...manifest.matchAll(new RegExp(`^${key} = "(.*)"`, "gm"))].map((match) => match[1]);
  const ids = declared("clientId");
  const addresses = declared("tokenUrl");
  assert.ok(ids.length > 0 && ids.length === addresses.length, "the Google accounts cannot be read");
  for (const [index, clientId] of ids.entries()) {
    assert.deepEqual(
      clients.find((client) => client.clientId === clientId && client.tokenUrl === addresses[index]),
      { clientId, clientSecret: "${JARVIS_GOOGLE_CLIENT_SECRET}", tokenUrl: addresses[index] },
    );
  }
});
