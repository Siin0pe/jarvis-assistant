// The keyboard in a row of choices (`Segmented`, `Tabs`): the four arrows
// move from one to the next, wrapping at the ends, Home and End go to the
// first and the last, as in a side menu.
import { menuTarget } from "../nav/menu";

/** The choice `key` moves to, or `null` when the key is not the row's. */
export function rovingTarget(key: string, index: number, count: number): number | null {
  const vertical = key === "ArrowLeft" ? "ArrowUp" : key === "ArrowRight" ? "ArrowDown" : key;
  return menuTarget(vertical, index, count);
}
