// Switching between the main window and the reduced one: the
// orb's window shows before the main one hides, so the HUD never vanishes
// in between. The main window comes back as the settings « Affichage » say,
// full screen by default, from the task bar if it was minimized. Through Tauri's
// window API, with exactly the permissions of `capabilities/`
// (`get-all-windows`, `show`, `hide`, `unminimize`, `set-focus`,
// `set-simple-fullscreen`, `is-visible`, `is-minimized`).

import { getCurrentWindow, Window } from "@tauri-apps/api/window";

/** The main window's label, in `tauri.conf.json`. */
export const MAIN_WINDOW = "main";
/** The reduced window's label, in `tauri.conf.json`. */
export const ORB_WINDOW = "orb";

/** Moves the HUD between its two windows. */
export interface WindowSwitch {
  /** Shows the orb's window, then hides the main one. */
  reduce(): Promise<void>;
  /**
   * Shows the main window, full screen when that is its mode, out of the
   * task bar, and gives it the focus, then hides the orb's.
   */
  restore(): Promise<void>;
  /** Whether the main window is hidden or in the task bar: the orb shows. */
  reduced(): Promise<boolean>;
}

/** What the switch needs of a window. */
export interface WindowHandle {
  show(): Promise<void>;
  hide(): Promise<void>;
  /** Takes it back from the task bar; nothing when it is not minimized. */
  unminimize(): Promise<void>;
  setFocus(): Promise<void>;
  isVisible(): Promise<boolean>;
  isMinimized(): Promise<boolean>;
  /**
   * Full screen without a Space of its own on macOS, the full screen
   * elsewhere (`hud_windows.rs`); nothing when the window already fills it.
   */
  setSimpleFullscreen(fullscreen: boolean): Promise<void>;
}

/** What the switch needs of Tauri: Tauri's API in the app, a fake in tests. */
export interface Windows {
  /** A window by its label, `null` when there is none. */
  byLabel(label: string): Promise<WindowHandle | null>;
}

/**
 * A switch over `windows`. `moved` is called once a switch is over, failed or
 * not: no event tells the shell a window was shown or hidden, so the page
 * reports again and the shell looks at both. `fills` says whether the main
 * window fills the screen: in another mode, the shell alone sizes it
 * (`hud_windows/display.rs`), and it comes back as it was.
 */
export function windowSwitch(
  windows: Windows,
  moved: () => void = () => {},
  fills: () => boolean = () => true,
): WindowSwitch {
  const get = async (label: string): Promise<WindowHandle> => {
    const window = await windows.byLabel(label);
    if (window === null) throw new Error(`no window labelled ${label}`);
    return window;
  };
  const reduce = async () => {
    const [orb, main] = await Promise.all([get(ORB_WINDOW), get(MAIN_WINDOW)]);
    await orb.show();
    await main.hide();
  };
  const restore = async () => {
    const [main, orb] = await Promise.all([get(MAIN_WINDOW), get(ORB_WINDOW)]);
    await main.show();
    // Showing a minimized window leaves it in the task bar.
    await main.unminimize();
    // Asked every time, a refusal logged: see `hud_windows::bring_back`.
    if (fills()) {
      await main.setSimpleFullscreen(true).catch((e: unknown) => {
        console.warn("the main window could not fill the screen", e);
      });
    }
    await main.setFocus();
    await orb.hide();
  };
  const reduced = async () => {
    const main = await get(MAIN_WINDOW);
    const [visible, minimized] = await Promise.all([main.isVisible(), main.isMinimized()]);
    return !visible || minimized;
  };
  return {
    reduce: () => reduce().finally(moved),
    restore: () => restore().finally(moved),
    reduced,
  };
}

/** The switch of the app, over Tauri's windows. */
export function tauriWindowSwitch(moved: () => void, fills: () => boolean): WindowSwitch {
  return windowSwitch({ byLabel: (label) => Window.getByLabel(label) }, moved, fills);
}

/** The label of the window this page runs in, `null` outside Tauri. */
export function currentWindowLabel(): string | null {
  return "__TAURI_INTERNALS__" in window ? getCurrentWindow().label : null;
}
