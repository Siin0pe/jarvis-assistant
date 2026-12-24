// What a paste holds, and where a pasted image goes: a request carries
// paths, so the shell makes the image a file, at the place the user chooses
// in the system's dialog. The page writes none (`docs/rules/security.md`).
import { invoke } from "@tauri-apps/api/core";

/** The images a paste can save (`pasted_image.rs`), by type. */
const IMAGES: ReadonlySet<string> = new Set(["image/png", "image/jpeg"]);

/** What was copied: its text, else its files. */
export interface Pasted {
  /** Empty when only files were copied. Word and Excel copy a picture of the text too: the text wins. */
  text: string;
  files: readonly Blob[];
}

/** What a paste event brings. */
export function pastedBy(data: DataTransfer): Pasted {
  return { text: data.getData("text/plain"), files: [...data.files] };
}

/** What the clipboard holds, read on a press of « Coller »: the browser may refuse it. */
export async function readClipboard(): Promise<Pasted> {
  const files: Blob[] = [];
  for (const item of await navigator.clipboard.read()) {
    if (item.types.includes("text/plain")) {
      return { text: await (await item.getType("text/plain")).text(), files: [] };
    }
    const image = item.types.find((type) => IMAGES.has(type));
    if (image !== undefined) files.push(await item.getType(image));
  }
  return { text: "", files };
}

/** Whether `file` is an image a paste can save. */
export function isImage(file: Blob): boolean {
  return IMAGES.has(file.type);
}

/** Has the shell save `image` where the user says; its path, or `null` when they close the dialog. */
export async function saveImage(image: Blob): Promise<string | null> {
  return invoke<string | null>("save_image", new Uint8Array(await image.arrayBuffer()));
}
