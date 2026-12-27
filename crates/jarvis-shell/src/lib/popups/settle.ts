// When a popup's content is all in place. Its rows and lines come in after
// the frame's own entry has ended, so the owner draws frames until then; the
// screen look's dashes never stop.

import type { PopupView } from "../stores/hud";
import { linesSettledAfterMs, UNDO_MS } from "./file/change";
import { ENTER, rowsSettledAfterMs } from "./motion";
import { changeRowAtMs } from "./office/changes";

/** The instant, on the HUD's clock, from which `view`'s content no longer moves, `Infinity` if it never stops. */
export function contentSettledAtMs({ surface, shownAtMs }: PopupView): number {
  switch (surface.kind) {
    case "sources":
      return shownAtMs + rowsSettledAfterMs(surface.sources.length, false);
    case "file_change": {
      // A change shown already undone draws its undo from the opening.
      const undoMs = surface.status === "undone" ? UNDO_MS : 0;
      return shownAtMs + Math.max(undoMs, linesSettledAfterMs(surface.lines.length, false));
    }
    case "office_changes": {
      const count = surface.changes.length;
      return count === 0 ? shownAtMs : shownAtMs + changeRowAtMs(count - 1) + ENTER.durationMs;
    }
    // The ants march around the area as long as it is open.
    case "screen_look":
      return Number.POSITIVE_INFINITY;
  }
}
