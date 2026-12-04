import assert from "node:assert/strict";
import test from "node:test";

import { cacheFamily, staleCaches } from "./cache-cleanup.mjs";

function entry(id, key, createdAt, ref = "refs/heads/main") {
  return { id, key, ref, created_at: createdAt, size_in_bytes: 1 };
}

test("strips the environment and manifest hashes of a rust-cache key", () => {
  assert.equal(cacheFamily("v0-rust-tauri-build-linux-Linux-x64-55590f80-e56d8a5d"), "v0-rust-tauri-build-linux-Linux-x64");
  assert.equal(cacheFamily("v0-rust-rust-macos-Darwin-arm64-8c98addd-163e648e"), "v0-rust-rust-macos-Darwin-arm64");
});

test("strips the lockfile hash of a setup-node key", () => {
  assert.equal(
    cacheFamily("node-cache-Windows-x64-npm-7cc836be38deaeeeb531670ce785d545be548f9df3802d78cc1debf763b6833b"),
    "node-cache-Windows-x64-npm",
  );
});

test("does not understand a key without a trailing hash", () => {
  assert.equal(cacheFamily("my-cache-Linux-x64"), null);
  assert.equal(cacheFamily("v0-rust-rust-Windows_NT-x64-ABCDEF12"), null);
  assert.equal(cacheFamily("deadbeef"), null);
});

test("keeps the newest entry of each family and deletes the older ones", () => {
  const entries = [
    entry(1, "v0-rust-rust-Windows_NT-x64-4e92d04a-b0852e76", "2026-12-04T19:54:00Z"),
    entry(2, "v0-rust-rust-Windows_NT-x64-4e92d04a-e56d8a5d", "2026-12-04T21:29:12Z"),
    entry(3, "v0-rust-rust-Windows_NT-x64-4e92d04a-163e648e", "2026-12-04T21:24:16Z"),
    entry(4, "v0-rust-msrv-Windows_NT-x64-ec1c6fa1-10f9e28b", "2026-12-04T18:11:05Z"),
  ];
  assert.deepEqual(
    staleCaches(entries).map((stale) => stale.id),
    [1, 3],
  );
});

test("a toolchain change supersedes the entry of the old toolchain", () => {
  const entries = [
    entry(1, "v0-rust-rust-linux-Linux-x64-55590f80-e56d8a5d", "2026-12-04T21:27:27Z"),
    entry(2, "v0-rust-rust-linux-Linux-x64-0a1b2c3d-e56d8a5d", "2026-12-05T08:00:00Z"),
  ];
  assert.deepEqual(staleCaches(entries).map((stale) => stale.id), [1]);
});

test("never compares jobs, systems or refs with each other", () => {
  const entries = [
    entry(1, "v0-rust-rust-Windows_NT-x64-4e92d04a-b0852e76", "2026-12-04T19:54:00Z"),
    entry(2, "v0-rust-rust-linux-Linux-x64-55590f80-e56d8a5d", "2026-12-04T21:27:27Z"),
    entry(3, "v0-rust-rust-macos-Darwin-arm64-8c98addd-e56d8a5d", "2026-12-04T21:26:34Z"),
    entry(4, "v0-rust-rust-Windows_NT-x64-4e92d04a-e56d8a5d", "2026-12-05T08:00:00Z", "refs/pull/26/merge"),
    entry(5, "node-cache-Linux-x64-npm-7cc836be38deaeeeb531670ce785d545be548f9df3802d78cc1debf763b6833b", "2026-12-04T19:55:29Z"),
  ];
  assert.deepEqual(staleCaches(entries), []);
});

test("keeps a key it does not understand", () => {
  const entries = [
    entry(1, "custom-cache-Linux", "2026-12-01T00:00:00Z"),
    entry(2, "custom-cache-Linux", "2026-12-04T00:00:00Z"),
  ];
  assert.deepEqual(staleCaches(entries), []);
});

test("rejects an unreadable creation date instead of guessing an order", () => {
  const entries = [
    entry(1, "v0-rust-msrv-Windows_NT-x64-ec1c6fa1-10f9e28b", "yesterday"),
    entry(2, "v0-rust-msrv-Windows_NT-x64-ec1c6fa1-b0852e76", "2026-12-04T19:53:22Z"),
  ];
  assert.throws(() => staleCaches(entries), /unreadable created_at/);
});

test("rejects an entry without a key", () => {
  assert.throws(() => staleCaches([{ id: 7, ref: "refs/heads/main", created_at: "2026-12-04T00:00:00Z" }]), /missing key or ref/);
});
