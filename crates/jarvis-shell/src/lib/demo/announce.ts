// Lets the keyboard walk (`bench/keyboard.mjs`) read what a demo sends: each
// command goes out as a window event before the demo answers it. Dev only.

import type { Send } from "../bridge/send";

export function announced(send: Send): Send {
  return (command) => {
    window.dispatchEvent(new CustomEvent("jarvis:demo-command", { detail: command }));
    return send(command);
  };
}
