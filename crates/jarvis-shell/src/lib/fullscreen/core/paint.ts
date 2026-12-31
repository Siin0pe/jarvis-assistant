// Draws one frame of the central core on a 2D canvas: the sweep, the
// graduated ring, the arcs with their amber mark, the spectrum and the inner
// circle. One canvas costs a machine without a GPU far less than five SVG
// layers composited at every frame (ENF-02, measured). Geometry
// from `Main.dc.html`, on its 560 px square.
import type { Ripple } from "../../wake";
import { BAR_COUNT, BAR_PHASES, type Frame } from "./motion";

/** The core's side, in CSS px. */
export const SIZE = 560;
const C = SIZE / 2;
const DEG = Math.PI / 180;

/** The colours a frame is drawn with, read from the theme's tokens. */
export interface Palette {
  /** Graduations and fixed circles. */
  accent: string;
  /** The state's colour: arcs and sweep. */
  core: string;
  /** The spectrum's colour. */
  bar: string;
  /** The arcs' mark. */
  mark: string;
}

/** The 2D context calls `paint` makes, so a test can record them. */
export type Paint = Pick<
  CanvasRenderingContext2D,
  | "setTransform"
  | "clearRect"
  | "save"
  | "restore"
  | "translate"
  | "rotate"
  | "beginPath"
  | "moveTo"
  | "lineTo"
  | "arc"
  | "stroke"
  | "fill"
  | "setLineDash"
  | "strokeStyle"
  | "fillStyle"
  | "lineWidth"
  | "lineCap"
  | "lineDashOffset"
  | "globalAlpha"
>;

const TICKS = Array.from({ length: 180 }, (_, i) => {
  const a = (i / 180) * 2 * Math.PI;
  const major = i % 15 === 0;
  return { sin: Math.sin(a), cos: Math.cos(a), inner: major ? 254 : 264, major };
});
const BARS = Array.from({ length: BAR_COUNT }, (_, i) => {
  const a = (i / BAR_COUNT) * 2 * Math.PI;
  return { sin: Math.sin(a), cos: Math.cos(a) };
});
/** How far from the centre the rings reach, in px: the graduations. */
export const RINGS_RADIUS = 272;
/** The arcs of `r2`: dash and gap lengths along the circle, in px. */
const ARCS = [230, 112, 60, 112, 300, 156, 40, 360];
/** The amber mark: 26 px, 640 px along the arcs' circle. */
const MARK = [26, 1344];
const MARK_OFFSET = -640;

/** The wake's ring: from the centre's edge to the core's. */
const RIPPLE_FROM = 130;
const RIPPLE_TO = SIZE / 2 - 2;

/**
 * Draws `frame` on `g`, a canvas of {@link SIZE} CSS px at `scale` device px
 * each, and the wake's `ripple` over it.
 */
export function paint(g: Paint, frame: Frame, colors: Palette, scale: number, ripple: Ripple | null = null): void {
  g.setTransform(scale, 0, 0, scale, 0, 0);
  g.clearRect(0, 0, SIZE, SIZE);

  // The sweep line and its dot.
  g.save();
  turn(g, frame.sweep);
  g.globalAlpha = 0.35;
  g.strokeStyle = colors.core;
  g.lineWidth = 1;
  g.beginPath();
  g.moveTo(0, 0);
  g.lineTo(0, -218);
  g.stroke();
  g.globalAlpha = 1;
  g.fillStyle = colors.core;
  g.beginPath();
  g.arc(0, -218, 2.5, 0, 2 * Math.PI);
  g.fill();
  g.restore();

  // `r1`: 180 graduations, a long one every 15.
  g.save();
  turn(g, frame.r1);
  g.strokeStyle = colors.accent;
  g.lineWidth = 1;
  for (const major of [false, true]) {
    g.globalAlpha = major ? 0.8 : 0.25;
    g.beginPath();
    for (const t of TICKS) {
      if (t.major !== major) continue;
      g.moveTo(RINGS_RADIUS * t.sin, -RINGS_RADIUS * t.cos);
      g.lineTo(t.inner * t.sin, -t.inner * t.cos);
    }
    g.stroke();
  }
  g.restore();

  // `r2`: a faint circle, the arcs and their mark, which start at 3 o'clock
  // and run clockwise as an SVG circle's dashes do.
  g.save();
  turn(g, frame.r2);
  circle(g, 236, colors.accent, 0.18, 1);
  g.setLineDash(ARCS);
  circle(g, 218, colors.core, 0.8, 3);
  g.setLineDash(MARK);
  g.lineDashOffset = MARK_OFFSET;
  circle(g, 218, colors.mark, 1, 3);
  g.restore();

  // The spectrum: 72 bars from 160 px out, one path for the bars of each
  // phase, which share an opacity; then the inner circle.
  g.save();
  g.translate(C, C);
  g.strokeStyle = colors.bar;
  g.lineWidth = 2;
  g.lineCap = "round";
  for (let p = 0; p < BAR_PHASES; p++) {
    g.globalAlpha = frame.opacity[p];
    g.beginPath();
    for (let i = p; i < BAR_COUNT; i += BAR_PHASES) {
      const b = BARS[i];
      const end = 160 + frame.length[i] * frame.shape[i];
      g.moveTo(160 * b.sin, -160 * b.cos);
      g.lineTo(end * b.sin, -end * b.cos);
    }
    g.stroke();
  }
  circle(g, 150, colors.accent, 0.3, 1);
  g.restore();

  if (ripple !== null) {
    g.save();
    g.translate(C, C);
    circle(g, RIPPLE_FROM + (RIPPLE_TO - RIPPLE_FROM) * ripple.spread, colors.core, ripple.opacity, 2);
    g.restore();
  }
}

/** Moves the origin to the centre, turned by `degrees` clockwise. */
function turn(g: Paint, degrees: number): void {
  g.translate(C, C);
  g.rotate(degrees * DEG);
}

function circle(g: Paint, r: number, color: string, alpha: number, width: number): void {
  g.globalAlpha = alpha;
  g.strokeStyle = color;
  g.lineWidth = width;
  g.beginPath();
  g.arc(0, 0, r, 0, 2 * Math.PI);
  g.stroke();
}
