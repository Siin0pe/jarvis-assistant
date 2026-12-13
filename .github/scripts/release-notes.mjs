// The notes of a release come from `RELEASE_NOTES.md`, one section per
// version, written in English for the people who install Jarvis: the updater
// shows them in the app. A tag whose version has no section, or an empty one,
// stops the release before anything is built. The caller appends the output
// to the workflow's step outputs as `notes`.

import { randomBytes } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

import { channelForTag, isAppVersion } from "./release-channel.mjs";

const HEADING = /^## (.*)$/;

/**
 * The sections of a notes file, by version. Every `## ` heading names an app
 * version once; what comes before the first heading is the file's own
 * introduction and belongs to no release.
 */
export function parseNotes(text) {
  const sections = new Map();
  let current;
  for (const [index, line] of text.split(/\r?\n/).entries()) {
    const heading = HEADING.exec(line);
    if (heading) {
      const version = heading[1].trim();
      if (!isAppVersion(version)) {
        throw new Error(
          `line ${index + 1}: heading ${JSON.stringify(version)}: expected X.Y.Z or X.Y.Z-beta.N`,
        );
      }
      if (sections.has(version)) {
        throw new Error(`line ${index + 1}: version ${version} has a second section`);
      }
      current = [];
      sections.set(version, current);
    } else if (current) {
      current.push(line);
    }
  }
  return new Map([...sections].map(([version, lines]) => [version, lines.join("\n").trim()]));
}

/** The notes of `version`, which must have a section that is not empty. */
export function notesForVersion(text, version) {
  const notes = parseNotes(text).get(version);
  if (notes === undefined) {
    throw new Error(`RELEASE_NOTES.md has no section « ## ${version} »: write its notes first`);
  }
  if (notes === "") {
    throw new Error(`RELEASE_NOTES.md: the section « ## ${version} » is empty`);
  }
  return notes;
}

/**
 * `notes` as a multiline step output, between delimiters it cannot contain
 * (GitHub Actions, « Multiline strings »).
 */
export function stepOutput(name, value, delimiter = `EOF_${randomBytes(16).toString("hex")}`) {
  if (value.split("\n").includes(delimiter)) {
    throw new Error(`the ${name} output contains its delimiter`);
  }
  return `${name}<<${delimiter}\n${value}\n${delimiter}\n`;
}

function main(tag, file = "RELEASE_NOTES.md") {
  if (tag === undefined) {
    throw new Error("usage: release-notes.mjs vX.Y.Z[-beta.N] [RELEASE_NOTES.md]");
  }
  const { version } = channelForTag(tag);
  process.stdout.write(stepOutput("notes", notesForVersion(readFileSync(file, "utf8"), version)));
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  try {
    main(process.argv[2], process.argv[3]);
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
}
