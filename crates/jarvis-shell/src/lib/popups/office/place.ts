// Where the render's card sits: under the changes' card, or beside it on a
// window too short to show the slide there.

/** The gap between the two cards, as the mockup stacks them. */
export const STACK_GAP_PX = 16;

/** The side cards' margin and width (`PopupFrame`, `placement="side"`). */
const EDGE_PX = 48;
const CARD_PX = 448;

/** Under this room, the card's heading, its slide (120 px at least) and its verdict do not fit. */
const SLIDE_ROOM_PX = 300;

/** The second card's place, for a stacked top of `under` px. */
export function secondCard(under: number, windowHeight: number): { top: number; right: number } {
  if (windowHeight - under - EDGE_PX >= SLIDE_ROOM_PX) return { top: under, right: EDGE_PX };
  return { top: EDGE_PX, right: EDGE_PX + CARD_PX + STACK_GAP_PX };
}
