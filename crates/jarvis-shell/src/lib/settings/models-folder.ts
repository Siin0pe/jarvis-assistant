// The « Dossier des modèles » row's picker, refusal words and shared types.

import { open } from "@tauri-apps/plugin-dialog";

import type { CommandError } from "../protocol/CommandError";
import { texts } from "../texts";

/** Asks for one folder and answers its absolute path, `null` when cancelled. */
export type PickFolder = () => Promise<string | null>;

/** The system's folder picker. */
export const pickFolder: PickFolder = async () => {
  const picked = await open({
    directory: true,
    multiple: false,
    title: texts.modelsFolder.pickTitle,
  });
  return typeof picked === "string" ? picked : null;
};

/** Why a `modelsFolder.*` command was refused, in the user's words. */
export function refusalText(error: CommandError): string {
  if (error.code === "models_folder_failed") {
    return texts.modelsFolder.failures[error.failure];
  }
  return texts.modelsFolder.refused;
}
