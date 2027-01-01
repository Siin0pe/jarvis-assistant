import type { Action } from "svelte/action";

/**
 * Brings a step's message into view above the window's actions, when it appears
 * and each time the problem it says changes. The focus stays where it is.
 */
export const reveal: Action<HTMLElement, unknown> = (node) => {
  const show = () => node.scrollIntoView({ block: "nearest" });
  show();
  return { update: show };
};
