// The HUD's unit, and the sizes of `tokens.css` that code needs as numbers:
// `scale.test.ts` fails when one differs from the style.

/** The window the sizes are written for, in px. */
export const REFERENCE = { width: 1440, height: 900 } as const;

/**
 * The unit in px on a window of this size: 1 at the reference, growing a third
 * as fast as a larger window and shrinking half as fast as a smaller one, no
 * lower than 0.8.
 */
export function unit(width: number, height: number): number {
  const ratio = Math.min(width / REFERENCE.width, height / REFERENCE.height);
  return ratio > 1 ? 1 + (ratio - 1) / 3 : Math.max(0.8, 1 + (ratio - 1) / 2);
}

/** A size at the reference and the lowest it goes, in px. */
export interface Size {
  size: number;
  floor: number;
}

export const SIZES = {
  "--space-8": { size: 8, floor: 0 },
  "--space-12": { size: 12, floor: 0 },
  "--text-body": { size: 14, floor: 13 },
  "--text-subtitle": { size: 21, floor: 18 },
  "--text-title": { size: 28, floor: 23 },
  "--target-compact": { size: 32, floor: 28 },
} as const satisfies Record<string, Size>;

/** A token's value in px, at the unit `p`. */
export function sized(token: keyof typeof SIZES, p: number): number {
  const { size, floor } = SIZES[token];
  return Math.max(floor, size * p);
}

/** Writes the unit on the window's root, and again at each resize. */
export function followUnit(view: Window): void {
  const write = (): void => {
    view.document.documentElement.style.setProperty("--p", `${unit(view.innerWidth, view.innerHeight)}px`);
  };
  write();
  view.addEventListener("resize", write);
}
