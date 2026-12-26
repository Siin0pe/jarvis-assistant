# ADR-0163: One visual signature, opaque panels

- Status: Proposed
- Date: 2026-12-26
- Ticket: JAR-341

## Context

The mockups frame the same cards in two ways, corner brackets and cut corners, and let the backdrop through the panels (55 % glass in the dark theme, 70 % in the light one). They also write text in thirteen sizes, seven of them about 1 px apart, and space with nineteen steps.

## Decision

1. **The signature is the chamfer.** A framed surface takes `.chamfered` (`design/base.css`): a hairline and two cut corners, drawn on `::before` and `::after`. There are no brackets.
2. **A panel is opaque**, in `--color-surface`, as are the approval card and a function's window, which cover text. The messages, the reply bubble, the orb's menu, the header's help and the waiting screen stay on `--color-scrim`; the Office side card and the start-up question take the frame's ground.
3. **Seven text sizes** (12, 14, 16, 20, 28, 44, 57 px) and **eight spaces** on a 4 px grid (4, 8, 12, 16, 24, 32, 48, 64 px), held by `design/scale.test.ts`.

This departs from the mockups, which still give colors, shapes and motion.

## Consequences

- From 1,152 to 1,296 px of width, Sources and Activity cover the outer rings of the central core instead of showing them through. Under 1,152 px and under 1005 px of height, the panels keep their text size, narrow to 264 px past the function bar, and the core shrinks to fit between them.
- Under 720 px of height, the answer shows two lines, so the panels have 160 px at 960 × 600; past it they scroll inside their frame.
- The full screen writes an answer at 28 px (20 px when long) and keeps 337 px under the core, which is drawn a little smaller.

## Considered and rejected

- **Brackets**: they say nothing a cut corner does not, and the buttons and cards are already chamfered.
- **A `Frame.svelte` component**: the framed surfaces are a `section`, a `nav` and two `dialog`s; a class fits each as it is.
- **Keeping the glass**: the core and the backdrop showed through the text of the panels.
