// Switching between the main window and the reduced one (JAR-136): the
// orb's window shows before the main one hides, so the HUD never vanishes
// in between. Through Tauri's window API, with exactly the permissions of
// `capabilities/` (`get-all-windows`, `show`, `hide`, `set-focus`).

import { getCurrentWindow, Window } from "@tauri-apps/api/window";

/** The main window's label, in `tauri.conf.json`. */
export const MAIN_WINDOW = "main";
/** The reduced window's label, in `tauri.conf.json`. */
export const ORB_WINDOW = "orb";

/** Moves the HUD between its two windows. */
export interface WindowSwitch {
  /** Shows the orb's window, then hides the main one. */
  reduce(): Promise<void>;
  /** Shows the main window and gives it the focus, then hides the orb's. */
  restore(): Promise<void>;
}

/** What the switch needs of a window. */
export interface WindowHandle {
  show(): Promise<void>;
  hide(): Promise<void>;
  setFocus(): Promise<void>;
}

/** What the switch needs of Tauri: Tauri's API in the app, a fake in tests. */
export interface Windows {
  /** A window by its label, `null` when there is none. */
  byLabel(label: string): Promise<WindowHandle | null>;
}

/** A switch over `windows`. */
export function windowSwitch(windows: Windows): WindowSwitch {
  const get = async (label: string): Promise<WindowHandle> => {
    const window = await windows.byLabel(label);
    if (window === null) throw new Error(`no window labelled ${label}`);
    return window;
  };
  return {
    async reduce() {
      const [orb, main] = await Promise.all([get(ORB_WINDOW), get(MAIN_WINDOW)]);
      await orb.show();
      await main.hide();
    },
    async restore() {
      const [main, orb] = await Promise.all([get(MAIN_WINDOW), get(ORB_WINDOW)]);
      await main.show();
      await main.setFocus();
      await orb.hide();
    },
  };
}

/** The switch of the app, over Tauri's windows. */
export function tauriWindowSwitch(): WindowSwitch {
  return windowSwitch({ byLabel: (label) => Window.getByLabel(label) });
}

/** The label of the window this page runs in, `null` outside Tauri. */
export function currentWindowLabel(): string | null {
  return "__TAURI_INTERNALS__" in window ? getCurrentWindow().label : null;
}
