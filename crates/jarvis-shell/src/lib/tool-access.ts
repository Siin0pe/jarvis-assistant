// What a tool does to the data, read from its manifest's `access`: a leaf
// the settings and the function windows both import.
import type { ToolAccess } from "./protocol/ToolAccess";

/** Whether the tool only reads: the core neither announces nor asks it. */
export function readsOnly(access: ToolAccess): boolean {
  return access === "reads" || access === "readsShallow";
}
