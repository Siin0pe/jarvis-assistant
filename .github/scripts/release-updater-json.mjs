// Builds the Tauri v2 updater manifest (`latest.json`) once both the Windows
// NSIS installer and the Linux AppImage have been built and signed.
//
// Generating the file in one step after both builds finish avoids the
// concurrent read-modify-write race on `latest.json` and lets Windows and
// Linux build in parallel before a single `release` environment approval signs
// and publishes both together.

import { readFileSync, writeFileSync } from "node:fs";
import { basename, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";

import { channelForTag } from "./release-channel.mjs";

export const REPO_PATTERN = /^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/;

/**
 * The public GitHub Release download URL for an uploaded asset.
 *
 * Uses `releases/download/<tag>/<file>` rather than an asset API ID so the URL
 * works on both published beta prereleases and live Releases once their draft
 * is published, without hitting unauthenticated GitHub REST API rate limits.
 */
export function assetDownloadUrl(repo, tag, fileName) {
  if (typeof repo !== "string" || !REPO_PATTERN.test(repo)) {
    throw new Error(`expected an owner/repo slug, got ${JSON.stringify(repo)}`);
  }
  channelForTag(tag);
  if (
    typeof fileName !== "string" ||
    fileName.length === 0 ||
    fileName === "." ||
    fileName === ".." ||
    /[/\\\t\r\n]/.test(fileName)
  ) {
    throw new Error(`invalid release asset file name: ${JSON.stringify(fileName)}`);
  }
  return `https://github.com/${repo}/releases/download/${tag}/${encodeURIComponent(fileName)}`;
}

function platformEntry(repo, tag, platform, label) {
  if (!platform || typeof platform !== "object") {
    throw new Error(`${label} platform metadata is required`);
  }
  const signature = typeof platform.signature === "string" ? platform.signature.trim() : "";
  if (signature === "") {
    throw new Error(`${label} signature is empty`);
  }
  return {
    signature,
    url: assetDownloadUrl(repo, tag, platform.fileName),
  };
}

/**
 * Builds the `latest.json` object expected by `tauri-plugin-updater` for both
 * Windows (NSIS) and Linux (AppImage).
 */
export function buildUpdaterJson({
  repo,
  tag,
  notes,
  windows,
  linux,
  pubDate = new Date().toISOString(),
}) {
  const { version } = channelForTag(tag);
  const trimmedNotes = typeof notes === "string" ? notes.trim() : "";
  if (trimmedNotes === "") {
    throw new Error("release notes must not be empty");
  }
  if (typeof pubDate !== "string" || Number.isNaN(Date.parse(pubDate))) {
    throw new Error(`invalid pub_date: ${JSON.stringify(pubDate)}`);
  }

  const winEntry = platformEntry(repo, tag, windows, "windows");
  const linuxEntry = platformEntry(repo, tag, linux, "linux");

  return {
    version,
    notes: trimmedNotes,
    pub_date: pubDate,
    platforms: {
      "windows-x86_64": winEntry,
      "windows-x86_64-nsis": { ...winEntry },
      "linux-x86_64": linuxEntry,
      "linux-x86_64-appimage": { ...linuxEntry },
    },
  };
}

/**
 * Reads the release notes and the `.sig` files beside the two signed
 * installers, builds `latest.json`, and writes it to `outFile`.
 */
export function writeUpdaterJsonFromFiles({
  repo,
  tag,
  notesFile,
  windowsInstaller,
  linuxInstaller,
  outFile,
  pubDate,
}) {
  const manifest = buildUpdaterJson({
    repo,
    tag,
    notes: readFileSync(notesFile, "utf8"),
    windows: {
      fileName: basename(windowsInstaller),
      signature: readFileSync(`${windowsInstaller}.sig`, "utf8"),
    },
    linux: {
      fileName: basename(linuxInstaller),
      signature: readFileSync(`${linuxInstaller}.sig`, "utf8"),
    },
    pubDate,
  });
  writeFileSync(outFile, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
  return manifest;
}

function main(argv) {
  const { values } = parseArgs({
    args: argv,
    options: {
      repo: { type: "string" },
      tag: { type: "string" },
      "notes-file": { type: "string" },
      windows: { type: "string" },
      linux: { type: "string" },
      out: { type: "string" },
    },
    strict: true,
    allowPositionals: false,
  });
  for (const key of ["repo", "tag", "notes-file", "windows", "linux", "out"]) {
    if (!values[key]) {
      throw new Error(`missing required option --${key}`);
    }
  }
  writeUpdaterJsonFromFiles({
    repo: values.repo,
    tag: values.tag,
    notesFile: values["notes-file"],
    windowsInstaller: values.windows,
    linuxInstaller: values.linux,
    outFile: values.out,
  });
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  try {
    main(process.argv.slice(2));
  } catch (error) {
    console.error(error instanceof Error ? error.message : error);
    process.exit(1);
  }
}
