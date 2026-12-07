// Where the store's events come from: the core through Tauri (JAR-17,
// JAR-137) or a demo replay (`?demo=`, dev only). Only the source changes.

import type { EventEnvelope } from "../protocol/EventEnvelope";

/** Receives each event, in order. */
export type EventSink = (envelope: EventEnvelope) => void;

/** A stream of core events. */
export interface EventSource {
  /** Starts sending events to `sink`; the returned function stops it. */
  start(sink: EventSink): () => void;
}
