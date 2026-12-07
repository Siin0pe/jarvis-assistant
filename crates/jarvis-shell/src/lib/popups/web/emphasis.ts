// What puts a source forward (JAR-161): the pointer on a citation or a
// source, or the keyboard focus on one. The two are kept apart, so the
// pointer crossing another citation does not take the emphasis away from
// the one the focus is on.

/** Reports which source, by its number, the pointer or the focus is on. */
export interface EmphasisReport {
  onhover: (number: number | null) => void;
  onfocusmove: (number: number | null) => void;
}

/** The four handlers that report `number` to `report`, spread on a citation or a source. */
export function emphasisHandlers(number: number, { onhover, onfocusmove }: EmphasisReport) {
  return {
    onpointerenter: () => onhover(number),
    onpointerleave: () => onhover(null),
    onfocus: () => onfocusmove(number),
    onblur: () => onfocusmove(null),
  };
}
