// Durations as the full screen writes them, in French with one decimal:
// the core's first word (« 1,3 ») and the Activity panel's steps (« 0,4 s »).

const FIGURE = new Intl.NumberFormat("fr-FR", { minimumFractionDigits: 1, maximumFractionDigits: 1 });

/** `ms` in seconds, one decimal: « 1,3 ». */
export function secondsFigure(ms: number): string {
  return FIGURE.format(ms / 1_000);
}

/** `ms` in seconds with the unit: « 0,4 s ». */
export function seconds(ms: number): string {
  return `${secondsFigure(ms)} s`;
}
