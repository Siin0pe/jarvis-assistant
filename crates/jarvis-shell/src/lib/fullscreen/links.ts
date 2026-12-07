// The full screen's layout at the mockup's 1440 px (`Main.dc.html`), and the
// links from the central core to its panels: from a dot on the core's arcs,
// 60 px level, 40 px up at 45°, then level to the panel's edge. The panels
// keep to the sides and the core to the centre, so only the last segment
// grows with the window. `FullScreen.svelte` places the core and the panels
// from the same numbers.

import { SIZE } from "./core/paint";

/** Where the core and the panels sit, in px. */
export const LAYOUT = {
  /** The core's top; it is centred across. */
  coreTop: 100,
  /** The core's side. */
  coreSize: SIZE,
  /** The panels' top, their distance from the window's sides, and their width. */
  panelTop: 196,
  panelMargin: 56,
  panelWidth: 320,
} as const;

/** The dot's height and its distance from the core's centre, in px. */
const DOT = { y: 300, dx: 208 } as const;

/** One link: its polyline's points, as SVG writes them, and its dot. */
export interface Link {
  points: string;
  dot: { x: number; y: number };
}

/** The link to the panel on `side`, for a window `width` px wide. */
export function linkPoints(side: "left" | "right", width: number): Link {
  const centre = width / 2;
  const sign = side === "left" ? -1 : 1;
  const x = (dx: number) => centre + sign * dx;
  const dot = { x: x(DOT.dx), y: DOT.y };
  const points: [number, number][] = [
    [dot.x, DOT.y],
    [x(DOT.dx + 60), DOT.y],
    [x(DOT.dx + 100), DOT.y - 40],
    [x(centre - LAYOUT.panelMargin - LAYOUT.panelWidth), DOT.y - 40],
  ];
  return { points: points.map(([px, py]) => `${px},${py}`).join(" "), dot };
}
