// What the user closed on the full screen, one id per key in the webview's
// storage: it stays closed when the screen is left and opened again.

/** Where the HUD keeps the id the user closed last. */
export interface Closed {
  /** The id closed last; `null` when none, or when it cannot be read. */
  read(): string | null;
  /** Keeps `id` as closed. */
  write(id: string): void;
}

/**
 * The closed id under `key`, kept across restarts. A storage that refuses
 * (private mode, quota) keeps nothing: what was closed comes back at the
 * next opening, never the other way round.
 */
export function storedClosed(key: string): Closed {
  return {
    read() {
      try {
        return globalThis.localStorage?.getItem(key) ?? null;
      } catch (e: unknown) {
        console.warn("what was closed could not be read", key, e);
        return null;
      }
    },
    write(id) {
      try {
        globalThis.localStorage?.setItem(key, id);
      } catch (e: unknown) {
        console.warn("what was closed could not be kept", key, e);
      }
    },
  };
}
