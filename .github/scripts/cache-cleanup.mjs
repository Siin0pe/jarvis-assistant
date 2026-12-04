// Deletes the Actions cache entries that a newer entry supersedes (JAR-50).
//
// A cache key ends with hashes of its inputs: `Swatinem/rust-cache` writes
// `v0-rust-<job>-<os>-<arch>-<environment hash>-<manifest hash>`, and
// `actions/setup-node` writes `node-cache-<os>-<arch>-npm-<lockfile hash>`.
// When a manifest, a lockfile or the toolchain changes, the next run on `main`
// saves a new key and nothing deletes the old one: every change of
// `Cargo.lock` added one full set of Rust caches, and the repository went past
// GitHub's 10 GB limit.
//
// The key without its trailing hashes names a family (one job on one system).
// For each Git ref and family, only the most recently created entry is kept:
// it is the one the next run restores, by its exact key or as the prefix
// fallback of rust-cache. A key with no trailing hash is not understood and is
// kept.
//
// Usage: node .github/scripts/cache-cleanup.mjs [--dry-run]
// Environment: GITHUB_REPOSITORY (owner/name) and GH_TOKEN (actions: write).

import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const API = "https://api.github.com";
const PER_PAGE = 100;
// rust-cache and setup-node write lowercase hex digests of 8 characters or
// more; no job, system or architecture segment of a key looks like one.
const HASH_SEGMENT = /^[0-9a-f]{8,}$/;

/**
 * Returns the family of a cache key: the key without its trailing hashes.
 *
 * @param {string} key Cache key.
 * @returns {string | null} The family, or `null` when the key ends with no hash
 * (an unknown format, which is never deleted).
 */
export function cacheFamily(key) {
  const segments = key.split("-");
  let end = segments.length;
  while (end > 1 && HASH_SEGMENT.test(segments[end - 1])) {
    end -= 1;
  }
  if (end === segments.length) {
    return null;
  }
  return segments.slice(0, end).join("-");
}

function createdAt(entry) {
  const time = Date.parse(entry.created_at);
  if (Number.isNaN(time)) {
    throw new Error(`cache ${entry.id}: unreadable created_at ${JSON.stringify(entry.created_at)}`);
  }
  return time;
}

/**
 * Lists the entries that a newer entry of the same ref and family supersedes.
 *
 * @param {Array<{ id: number, key: string, ref: string, created_at: string, size_in_bytes: number }>} entries
 * Entries as returned by the REST API (`GET /repos/{owner}/{repo}/actions/caches`).
 * @returns {Array<object>} The entries to delete, oldest first within a family.
 */
export function staleCaches(entries) {
  const families = new Map();
  for (const entry of entries) {
    if (typeof entry.key !== "string" || typeof entry.ref !== "string") {
      throw new Error(`cache ${entry.id}: missing key or ref`);
    }
    const family = cacheFamily(entry.key);
    if (family === null) {
      continue;
    }
    const group = `${entry.ref}\n${family}`;
    if (!families.has(group)) {
      families.set(group, []);
    }
    families.get(group).push({ entry, time: createdAt(entry) });
  }

  const stale = [];
  for (const members of families.values()) {
    members.sort((a, b) => a.time - b.time || a.entry.id - b.entry.id);
    for (const member of members.slice(0, -1)) {
      stale.push(member.entry);
    }
  }
  return stale;
}

function request(token, method, path) {
  return fetch(`${API}${path}`, {
    method,
    headers: {
      Accept: "application/vnd.github+json",
      Authorization: `Bearer ${token}`,
      "X-GitHub-Api-Version": "2022-11-28",
    },
  });
}

async function listCaches(token, repository) {
  const entries = [];
  for (let page = 1; ; page += 1) {
    const response = await request(token, "GET", `/repos/${repository}/actions/caches?per_page=${PER_PAGE}&page=${page}`);
    if (!response.ok) {
      throw new Error(`listing the caches failed: HTTP ${response.status} ${await response.text()}`);
    }
    const body = await response.json();
    if (!Array.isArray(body.actions_caches)) {
      throw new Error("listing the caches returned no actions_caches array");
    }
    entries.push(...body.actions_caches);
    if (body.actions_caches.length < PER_PAGE) {
      return entries;
    }
  }
}

function megabytes(bytes) {
  return `${Math.round(bytes / 1024 / 1024)} MB`;
}

async function main() {
  const dryRun = process.argv.includes("--dry-run");
  const token = process.env.GH_TOKEN;
  const repository = process.env.GITHUB_REPOSITORY;
  if (!token || !repository) {
    throw new Error("GH_TOKEN and GITHUB_REPOSITORY must be set");
  }

  const entries = await listCaches(token, repository);
  const stale = staleCaches(entries);
  const total = entries.reduce((sum, entry) => sum + entry.size_in_bytes, 0);
  const freed = stale.reduce((sum, entry) => sum + entry.size_in_bytes, 0);
  console.log(`${entries.length} cache entries, ${megabytes(total)}; ${stale.length} superseded, ${megabytes(freed)}`);

  for (const entry of stale) {
    console.log(`${dryRun ? "would delete" : "deleting"} ${entry.ref} ${entry.key} (${megabytes(entry.size_in_bytes)})`);
    if (dryRun) {
      continue;
    }
    const response = await request(token, "DELETE", `/repos/${repository}/actions/caches/${entry.id}`);
    // 404: GitHub evicted the entry in the meantime, which is the goal.
    if (!response.ok && response.status !== 404) {
      throw new Error(`deleting cache ${entry.id} failed: HTTP ${response.status} ${await response.text()}`);
    }
  }
  console.log(`${dryRun ? "would keep" : "kept"} ${megabytes(total - freed)}`);
}

const isDirectRun =
  process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href;
if (isDirectRun) {
  main().catch((error) => {
    console.error(error instanceof Error ? error.message : error);
    process.exitCode = 1;
  });
}
