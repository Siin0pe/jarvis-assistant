// An approval card and the popups' frames share one page: a modal popup makes
// everything outside it inert, the card included. The card says it arrives, and
// each centred frame stands aside (non-modal) until the last card has left.
// Direct calls, not an effect: the frame must have stood aside by the time the
// card takes the focus.

/** A frame that is modal while no card waits. */
export interface Frame {
  standAside(): void;
  comeBack(): void;
}

const frames = new Set<Frame>();
let cards = 0;

/** Whether a card is in the page. */
export function cardWaits(): boolean {
  return cards > 0;
}

/** Tells `frame` of the cards, until the function returned is called. */
export function joinFrames(frame: Frame): () => void {
  frames.add(frame);
  return () => void frames.delete(frame);
}

/** A card is in the page until the function returned is called. */
export function cardArrives(): () => void {
  cards += 1;
  if (cards === 1) for (const frame of frames) frame.standAside();
  return () => {
    cards -= 1;
    if (cards === 0) for (const frame of frames) frame.comeBack();
  };
}
