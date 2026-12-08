// Durations as the full screen writes them, in French with one decimal:
// the Activity panel's steps and the footer's first token (« 0,4 s »).

const FIGURE = new Intl.NumberFormat("fr-FR", { minimumFractionDigits: 1, maximumFractionDigits: 1 });

/** `ms` in seconds with the unit: « 0,4 s ». */
export function seconds(ms: number): string {
  return `${FIGURE.format(ms / 1_000)} s`;
}
