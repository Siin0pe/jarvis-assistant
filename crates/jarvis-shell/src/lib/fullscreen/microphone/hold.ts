// Push to talk held by Space or by the pointer: one press and one release
// for the core, however many ways the hold ends (a key let go, the pointer
// lifted or taken away, the window that loses the focus, the screen left).

import type { Send } from "../../bridge/send";

/** A hold: `press` when it starts, `release` at every way it may end. */
export interface Hold {
  press: () => void;
  release: () => void;
}

/** Tells the core of a hold with `voice.ptt`. */
export function pushToTalk(send: Send): Hold {
  let held = false;
  // The HUD has no place to show a refusal: the core's state shows nothing
  // was opened.
  const tell = (pressed: boolean) => {
    held = pressed;
    void send({ type: "voice.ptt", pressed }).catch((error: unknown) => {
      console.error("push to talk did not reach the core", error);
    });
  };
  return {
    press: () => {
      if (!held) tell(true);
    },
    release: () => {
      if (held) tell(false);
    },
  };
}
