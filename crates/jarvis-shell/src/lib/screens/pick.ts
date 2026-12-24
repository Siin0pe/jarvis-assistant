// The system's file picker for « Utiliser ton propre modèle »: the HUD
// asks Tauri's dialog for one GGUF file and sends its path to the core. It
// never reads the file itself: the core checks it and reads it where it is.

import { open } from "@tauri-apps/plugin-dialog";
import { texts } from "../texts";

/** Asks for one file and answers its absolute path, `null` when cancelled. */
export type PickFile = () => Promise<string | null>;

/** Asks for one folder and answers its absolute path, `null` when cancelled. */
export type PickFolder = () => Promise<string | null>;

/** The system's picker, limited to GGUF files. */
export const pickGguf: PickFile = async () => {
  const picked = await open({
    multiple: false,
    directory: false,
    title: texts.journey.modelStep.pickTitle,
    filters: [{ name: texts.journey.modelStep.pickFilter, extensions: ["gguf"] }],
  });
  return typeof picked === "string" ? picked : null;
};

/** The system's picker, limited to one folder. */
export const pickFolder: PickFolder = async () => {
  const picked = await open({
    multiple: false,
    directory: true,
    title: texts.journey.folderStep.pickTitle,
  });
  return typeof picked === "string" ? picked : null;
};
