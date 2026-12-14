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

/** The choices of the row, each named as the user reads it. */
export function recognitionOptions(): SelectOption<RecognitionModel>[] {
  return RECOGNITION_MODELS.map((model) => ({ value: model, label: texts.recognition.models[model] }));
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
