// What a paste holds, and where a pasted image goes: a request carries
// paths, so the image becomes a file, at the place the user chooses in the
// system's dialog. The one file the page writes (`docs/rules/security.md`).
import { save } from "@tauri-apps/plugin-dialog";
import { writeFile } from "@tauri-apps/plugin-fs";
import { texts } from "../../texts";

/** The images a paste can save, by type, with the extension each is given. */
const IMAGES: ReadonlyMap<string, string> = new Map([
  ["image/png", "png"],
  ["image/jpeg", "jpg"],
]);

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

/**
 * Saves `image` where the user says and returns its path; `null` when they
 * close the dialog. Never over a file that exists.
 */
export async function saveImage(image: Blob): Promise<string | null> {
  const extension = IMAGES.get(image.type) ?? "png";
  const path = await save({
    title: texts.entry.saveImage,
    defaultPath: `image-${Date.now()}.${extension}`,
    filters: [{ name: extension.toUpperCase(), extensions: extension === "jpg" ? ["jpg", "jpeg"] : [extension] }],
  });
  if (path === null) return null;
  await writeFile(path, new Uint8Array(await image.arrayBuffer()), { createNew: true });
  return path;
}
