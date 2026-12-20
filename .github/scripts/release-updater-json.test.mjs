import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

import {
  assetDownloadUrl,
  buildUpdaterJson,
  writeUpdaterJsonFromFiles,
} from "./release-updater-json.mjs";

test("builds latest.json with both Windows and Linux platform keys for a beta release", () => {
  const manifest = buildUpdaterJson({
    repo: "Siin0pe/jarvis-assistant",
    tag: "v0.1.0-beta.9",
    notes: "- Four voices per language.\n- Muse Glimmer 1.5.\n",
    pubDate: "2026-12-20T22:22:15.916Z",
    windows: {
      fileName: "Jarvis_0.1.0-beta.9_x64-setup.exe",
      signature: "WIN_SIG_BASE64\n",
    },
    linux: {
      fileName: "Jarvis_0.1.0-beta.9_amd64.AppImage",
      signature: "LINUX_SIG_BASE64",
    },
  });

  assert.deepEqual(manifest, {
    version: "0.1.0-beta.9",
    notes: "- Four voices per language.\n- Muse Glimmer 1.5.",
    pub_date: "2026-12-20T22:22:15.916Z",
    platforms: {
      "windows-x86_64": {
        signature: "WIN_SIG_BASE64",
        url: "https://github.com/Siin0pe/jarvis-assistant/releases/download/v0.1.0-beta.9/Jarvis_0.1.0-beta.9_x64-setup.exe",
      },
      "windows-x86_64-nsis": {
        signature: "WIN_SIG_BASE64",
        url: "https://github.com/Siin0pe/jarvis-assistant/releases/download/v0.1.0-beta.9/Jarvis_0.1.0-beta.9_x64-setup.exe",
      },
      "linux-x86_64": {
        signature: "LINUX_SIG_BASE64",
        url: "https://github.com/Siin0pe/jarvis-assistant/releases/download/v0.1.0-beta.9/Jarvis_0.1.0-beta.9_amd64.AppImage",
      },
      "linux-x86_64-appimage": {
        signature: "LINUX_SIG_BASE64",
        url: "https://github.com/Siin0pe/jarvis-assistant/releases/download/v0.1.0-beta.9/Jarvis_0.1.0-beta.9_amd64.AppImage",
      },
    },
  });
});

test("builds latest.json for a live release tag", () => {
  const manifest = buildUpdaterJson({
    repo: "Siin0pe/jarvis-assistant",
    tag: "v0.1.0",
    notes: "- First stable release.",
    pubDate: "2026-12-21T10:00:00.000Z",
    windows: { fileName: "Jarvis_0.1.0_x64-setup.exe", signature: "W" },
    linux: { fileName: "Jarvis_0.1.0_amd64.AppImage", signature: "L" },
  });

  assert.equal(manifest.version, "0.1.0");
  assert.equal(
    manifest.platforms["windows-x86_64"].url,
    "https://github.com/Siin0pe/jarvis-assistant/releases/download/v0.1.0/Jarvis_0.1.0_x64-setup.exe",
  );
  assert.equal(
    manifest.platforms["linux-x86_64"].url,
    "https://github.com/Siin0pe/jarvis-assistant/releases/download/v0.1.0/Jarvis_0.1.0_amd64.AppImage",
  );
});

test("rejects invalid inputs before writing a manifest", () => {
  const valid = {
    repo: "Siin0pe/jarvis-assistant",
    tag: "v0.1.0-beta.9",
    notes: "- Change.",
    pubDate: "2026-12-20T22:22:15.916Z",
    windows: { fileName: "Jarvis_0.1.0-beta.9_x64-setup.exe", signature: "W" },
    linux: { fileName: "Jarvis_0.1.0-beta.9_amd64.AppImage", signature: "L" },
  };

  assert.throws(() => buildUpdaterJson({ ...valid, tag: "0.1.0" }));
  assert.throws(() => buildUpdaterJson({ ...valid, repo: "not-a-slug" }));
  assert.throws(() => buildUpdaterJson({ ...valid, notes: "   \n  " }));
  assert.throws(() => buildUpdaterJson({ ...valid, pubDate: "not-a-date" }));
  assert.throws(() =>
    buildUpdaterJson({ ...valid, windows: { fileName: "a.exe", signature: "  " } }),
  );
  assert.throws(() =>
    buildUpdaterJson({ ...valid, linux: { fileName: "../evil.AppImage", signature: "L" } }),
  );
  assert.throws(() => assetDownloadUrl("Siin0pe/jarvis-assistant", "v0.1.0", "dir/file.exe"));
});

test("writeUpdaterJsonFromFiles reads sibling .sig files and writes formatted JSON", () => {
  const dir = mkdtempSync(join(tmpdir(), "jarvis-updater-json-"));
  try {
    const win = join(dir, "Jarvis_0.1.0-beta.9_x64-setup.exe");
    const linux = join(dir, "Jarvis_0.1.0-beta.9_amd64.AppImage");
    const notes = join(dir, "notes.md");
    const out = join(dir, "latest.json");

    writeFileSync(win, "win");
    writeFileSync(`${win}.sig`, "SIGNED_WIN\n");
    writeFileSync(linux, "linux");
    writeFileSync(`${linux}.sig`, "SIGNED_LINUX\n");
    writeFileSync(notes, "- Shipped together.\n");

    writeUpdaterJsonFromFiles({
      repo: "Siin0pe/jarvis-assistant",
      tag: "v0.1.0-beta.9",
      notesFile: notes,
      windowsInstaller: win,
      linuxInstaller: linux,
      outFile: out,
      pubDate: "2026-12-20T22:22:15.916Z",
    });

    const parsed = JSON.parse(readFileSync(out, "utf8"));
    assert.equal(parsed.version, "0.1.0-beta.9");
    assert.equal(parsed.notes, "- Shipped together.");
    assert.equal(parsed.platforms["windows-x86_64"].signature, "SIGNED_WIN");
    assert.equal(parsed.platforms["windows-x86_64-nsis"].signature, "SIGNED_WIN");
    assert.equal(parsed.platforms["linux-x86_64"].signature, "SIGNED_LINUX");
    assert.equal(parsed.platforms["linux-x86_64-appimage"].signature, "SIGNED_LINUX");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
