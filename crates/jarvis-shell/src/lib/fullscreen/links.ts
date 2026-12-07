// The links from the central core to the full screen's panels (JAR-144),
// as the mockup draws them at 1440 px (`Main.dc.html`): from a dot on the
// core's arcs, 60 px level, 40 px up at 45°, then level to the panel's edge.
// The panels keep to the sides and the core to the centre, so only the last
// segment grows with the window.

/** The core's place on the screen, in px: its top and its radius (560 / 2). */
export const CORE = { top: 100, radius: 280 } as const;

/** The panels' outer margin and width, in px. */
const PANEL = { margin: 56, width: 320 } as const;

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
  const edge = side === "left" ? PANEL.margin + PANEL.width : width - PANEL.margin - PANEL.width;
  const dot = { x: x(DOT.dx), y: DOT.y };
  const points: [number, number][] = [
    [dot.x, DOT.y],
    [x(DOT.dx + 60), DOT.y],
    [x(DOT.dx + 100), DOT.y - 40],
    [edge, DOT.y - 40],
  ];
  return { points: points.map(([px, py]) => `${px},${py}`).join(" "), dot };
}
