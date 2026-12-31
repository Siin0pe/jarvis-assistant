// What a tool does to the data, read from its manifest's `effect`: a leaf
// the settings and the function windows both import.
import type { ToolEffect } from "./protocol/ToolEffect";

/** Whether the tool only reads: the core neither announces nor asks it. */
export function readsOnly(effect: ToolEffect): boolean {
  return !effect.changes;
}

/** Whether the tool deletes something, as the core's gate reads it. */
export function deletes(effect: ToolEffect): boolean {
  return effect.changes && !effect.reversible && !effect.leaves && effect.ask !== "never";
}
