// Where the store's events come from: the core through Tauri (JAR-17,
// JAR-137) or a demo replay (`?demo=`, dev only). Only the source changes.

import type { EventEnvelope } from "../protocol/EventEnvelope";
import type { Feed } from "../protocol/Feed";

/** Receives each event, in order. */
export type EventSink = (envelope: EventEnvelope) => void;

/** The core's state, to rebuild the store's from (JAR-137). */
export type Snapshot = Extract<Feed, { kind: "snapshot" }>;

/** Receives a snapshot: when the stream starts, and after it fell behind. */
export type SnapshotSink = (snapshot: Snapshot) => void;

/** A stream of core events. */
export interface EventSource {
  /**
   * Starts sending events to `sink`, and the core's snapshot to `reload`
   * first (a replay sends the demo core's); the returned function stops it.
   */
  start(sink: EventSink, reload: SnapshotSink): () => void;
}
