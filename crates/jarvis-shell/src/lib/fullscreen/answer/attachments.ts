// Only paths selected by the native dialog cross the bridge. The model
// requests actual content from the usual permission-checked tools.
import { open } from "@tauri-apps/plugin-dialog";
import { stat } from "@tauri-apps/plugin-fs";
import { texts } from "../../texts";

export const ONE_GB = 1_000_000_000;
const audioVideo = ["mp3", "wav", "flac", "m4a", "ogg", "mp4", "webm", "mov", "mkv"];
const images = ["jpg", "jpeg", "png"];
const extensions = ["txt", "md", "json", "csv", "log", "xml", "html", "pdf", "docx", ...images, ...audioVideo];

export interface Attachment {
  path: string;
  name: string;
  size: number;
  reader: "docx.read_file" | "study.read_course" | "files.read" | null;
}

export function reference(path: string, size: number): Attachment {
  const name = path.split(/[\\/]/).pop() ?? path;
  const ext = name.split(".").pop()?.toLowerCase() ?? "";
  if (!extensions.includes(ext) || Array.from(path).some(c => c.charCodeAt(0) < 32)) throw new Error("invalid file");
  let reader: Attachment["reader"] = "files.read";
  if (audioVideo.includes(ext)) reader = null;
  else if (ext === "docx") reader = size <= ONE_GB ? "docx.read_file" : null;
  else if (ext === "pdf") reader = size <= 64 * 1024 * 1024 ? "study.read_course" : null;
  else if (images.includes(ext) && size > 8 * 1024 * 1024) reader = null;
  return { path, name, size, reader };
}

export async function pickAttachments(): Promise<Attachment[]> {
  const paths = await open({ multiple: true, directory: false, title: texts.entry.attach,
    filters: [{ name: texts.entry.formats, extensions }] });
  const result: Attachment[] = [];
  for (const path of paths ?? []) {
    const info = await stat(path);
    if (!info.isFile) throw new Error("not a file");
    result.push(reference(path, info.size));
  }
  return result;
}

export function withAttachments(text: string, files: Attachment[]): string {
  if (!files.length) return text;
  const data = files.map(({ path, size, reader }) => ({ path, bytes: size, reader }));
  return [text, texts.entry.files, JSON.stringify(data)].join("\n");
}
