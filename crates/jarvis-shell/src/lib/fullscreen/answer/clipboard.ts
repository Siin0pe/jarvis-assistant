// The Clipboard API is called only from the user's Paste button.
// A normal Ctrl+V uses the browser's own paste event instead.
import { save } from "@tauri-apps/plugin-dialog";
import { writeFile } from "@tauri-apps/plugin-fs";
import { texts } from "../../texts";
import { reference, type Attachment } from "./attachments";

export async function clipboardContent(): Promise<string | Blob> {
  if (!navigator.clipboard.read) return navigator.clipboard.readText();
  for (const item of await navigator.clipboard.read()) {
    for (const mime of ["image/png", "image/jpeg", "text/plain"]) {
      if (!item.types.includes(mime)) continue;
      const data = await item.getType(mime);
      return mime === "text/plain" ? data.text() : data;
    }
  }
  return "";
}

export function acceptsImage(data: Blob): boolean {
  return ["image/png", "image/jpeg"].includes(data.type) && data.size <= 8 * 1024 * 1024;
}

export async function saveImage(data: Blob): Promise<Attachment | null> {
  if (!acceptsImage(data)) throw new Error("unsupported image");
  const ext = data.type === "image/png" ? "png" : "jpg";
  const path = await save({
    title: texts.entry.saveImage,
    defaultPath: `image-${Date.now()}.${ext}`,
    filters: [{name: ext.toUpperCase(), extensions: [ext]}],
  });
  if (!path) return null;
  if (!path.toLowerCase().endsWith("." + ext)) throw new Error("invalid extension");
  const file = reference(path, data.size);
  await writeFile(path, new Uint8Array(await data.arrayBuffer()), { createNew: true });
  return file;
}
