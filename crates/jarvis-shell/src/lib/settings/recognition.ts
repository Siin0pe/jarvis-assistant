// What the recognition model's row shows, read from the core's settings and
// its models' installation. Pure: the row only renders these. The core
// decides what is downloaded and when the model chosen is used.

import type { CommandError } from "../protocol/CommandError";
import type { ModelInstall } from "../protocol/ModelInstall";
import type { RecognitionModel } from "../protocol/RecognitionModel";
import { texts } from "../texts";
import type { SelectOption } from "../ui/Select.svelte";

/** The three models, from the lightest (`RecognitionModel::ALL`). */
export const RECOGNITION_MODELS: readonly RecognitionModel[] = ["light", "medium", "heavy"];

/**
 * The choices of the row, each named as the user reads it. The model chosen
 * says it downloads while a listening model is not installed, and drops its
 * size once they all are; another model keeps the size it would download.
 * The model the journey recommends for the processor says so (ADR-0114).
 */
export function recognitionOptions(
  chosen: RecognitionModel | null,
  models: ModelInstall | null,
  recommended: RecognitionModel | null = null,
): SelectOption<RecognitionModel>[] {
  const listening = models?.items.filter((item) => item.part === "listening") ?? [];
  const installed = listening.length > 0 && listening.every((item) => item.status.state === "ready");
  const downloading = listening.some((item) => item.status.state !== "ready" && item.status.state !== "failed");
  return RECOGNITION_MODELS.map((model) => {
    const label = recognitionLabel(model, chosen, installed, downloading);
    return { value: model, label: model === recommended ? texts.recognition.recommended(label) : label };
  });
}

/** One model's name, its size to download or « en cours ». */
function recognitionLabel(
  model: RecognitionModel,
  chosen: RecognitionModel | null,
  installed: boolean,
  downloading: boolean,
): string {
  const name = texts.recognition.models[model];
  const size = texts.recognition.sizes[model];
  if (model === chosen && downloading) return texts.recognition.inProgress(name);
  if (size === null || (model === chosen && installed)) return name;
  return texts.recognition.toDownload(name, size);
}

/** Whether `value`, read from a `<select>`, is a recognition model. */
export function isRecognitionModel(value: string): value is RecognitionModel {
  return (RECOGNITION_MODELS as readonly string[]).includes(value);
}

/**
 * The line under the row while a listening model downloads: once the
 * listening models are in, the only one that downloads is the model just
 * chosen. `null` when none does.
 */
export function recognitionDownload(models: ModelInstall | null): string | null {
  const item = models?.items.find((item) => item.part === "listening" && item.status.state !== "ready");
  if (item === undefined) return null;
  if (item.status.state === "failed") return texts.recognition.downloadFailed;
  const percent = item.totalBytes > 0 ? Math.floor((item.doneBytes * 100) / item.totalBytes) : 0;
  return texts.recognition.downloading(percent);
}

/** The core's refusal of a change, for the user. */
export function recognitionRefusal(error: CommandError): string {
  return error.code === "conflict" ? texts.recognition.conflict : texts.recognition.other;
}
