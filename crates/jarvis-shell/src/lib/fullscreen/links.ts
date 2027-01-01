// The line from the central core to the panel beside it: from a dot on the
// core's arcs, a level run, a 45° slope, then level to the panel's edge.

/** One link: its polyline's points, as SVG writes them, and its dot. */
export interface Link {
  points: string;
  dot: { x: number; y: number };
}

/** The dot from the core's top and centre, and the first run, at the core's scale 1. */
const DOT = { dx: 208, dy: 200, run: 60 } as const;
/** How far below a panel's top its link meets it, at the unit 1. */
const DROP = 24;
/** The shortest link worth drawing, in px. */
const SHORTEST = 12;

export interface LinkPlace {
  core: { x: number; top: number; scale: number };
  /** The window's width. */
  width: number;
  /** The panel's distance from the window's side, its width and its top. */
  side: number;
  sideWidth: number;
  top: number;
  unit: number;
}

/** The link to the panel on `to`; `null` when the panel reaches the core. */
export function linkLine(to: "left" | "right", place: LinkPlace): Link | null {
  const sign = to === "left" ? -1 : 1;
  const { core, width, side, sideWidth, top, unit } = place;
  const end = to === "left" ? side + sideWidth : width - side - sideWidth;
  const x = core.x + sign * DOT.dx * core.scale;
  const y = core.top + DOT.dy * core.scale;
  const endY = top + DROP * unit;
  const span = (end - x) * sign;
  if (span < SHORTEST) return null;
  const rise = Math.abs(endY - y);
  const turn = x + sign * Math.max(0, Math.min(DOT.run * core.scale, span - rise));
  const level = turn + sign * Math.min(rise, span);
  const points: [number, number][] = [
    [x, y],
    [turn, y],
    [level, endY],
    [end, endY],
  ];
  return { points: points.map(([px, py]) => `${px},${py}`).join(" "), dot: { x, y } };
}
