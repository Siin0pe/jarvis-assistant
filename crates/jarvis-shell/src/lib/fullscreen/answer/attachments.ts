// The files the user attaches to a request, as paths: the page
// never opens one. Which tool reads a file, and how large it may be, is for
// the model and the tool.
import { open } from "@tauri-apps/plugin-dialog";
import { texts } from "../../texts";

/** The files chosen in the system's picker; none when it was closed. */
export async function pickFiles(): Promise<string[]> {
  return (await open({ multiple: true, directory: false, title: texts.entry.attach })) ?? [];
}

/** `paths` then those of `added` not there yet: the core refuses a file attached twice. */
export function joined(paths: readonly string[], added: readonly string[]): string[] {
  return [...new Set([...paths, ...added])];
}
