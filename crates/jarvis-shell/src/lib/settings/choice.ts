// What a `ChoiceRow` shows: the settings it may change and its words.

/** The settings whose change starts the model again. */
export type ChoiceField = "screenReading" | "graphics";

/** The words of one row, from `texts`. */
export interface ChoiceWords<Value extends string> {
  title: string;
  choices: Record<Value, { title: string; help: string }>;
  /** Applies the choice moved with the arrow keys. */
  apply: string;
  conflict: string;
  other: string;
  unreachable: string;
}
