// Ending Jarvis from the reduced window (JAR-188): Tauri's core command
// `plugin:app|exit`, the JS `exit` of `@tauri-apps/api/app`, which calls
// `AppHandle::exit(0)` — exactly what the tray icon's « Quitter Jarvis »
// runs (JAR-186, `tray.rs`): `run_return` returns, `run` stops the core and
// writes the last log lines. The orb's capability grants it
// `core:app:allow-exit`; no Tauri app command is added for it.

import { exit } from "@tauri-apps/api/app";

/** What ends Jarvis: Tauri's in the app, a fake in tests. */
export type Quit = () => Promise<void>;

/** Ends Jarvis, as its tray icon's « Quitter Jarvis » does. */
export const quit: Quit = () => exit(0);
