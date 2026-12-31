# ADR-0163: One visual signature, opaque panels

- Status: Proposed
- Date: 2026-12-26, sizes amended 2026-12-30
- Ticket: JAR-341, JAR-821

## Context

The mockups frame the same cards in two ways, corner brackets and cut corners, and let the backdrop through the panels (55 % glass in the dark theme, 70 % in the light one). They also write text in thirteen sizes, seven of them about 1 px apart, and space with nineteen steps.

## Decision

1. **The signature is the chamfer.** A framed surface takes `.chamfered` (`design/base.css`): a hairline and two cut corners, drawn on `::before` and `::after`. There are no brackets.
2. **A panel is opaque**, in `--color-surface`, as are the approval card and a function's window, which cover text. The messages, the reply bubble, the orb's menu, the header's help and the waiting screen stay on `--color-scrim`; the Office side card and the start-up question take the frame's ground.
3. **The sizes are those of the validated mockup, at 1440 × 900**: five text sizes (12, 14, 17, 21, 28 px, floors 12, 13, 15, 18, 23), seven spaces (4, 8, 12, 16, 24, 32, 48), margins of 56 and 36, click targets of 40 and 32 px (floors 34 and 28) and 24 px for a link in a text, icons of 18 and 14 px; held by `design/scale.test.ts`.
4. **They follow one unit, `--p`**, that the HUD computes from its window and writes in px (`design/scale.ts`): 1 at 1440 × 900, 1.067 at 1920 × 1080, 0.944 at 1280 × 800, 0.833 at 960 × 600. A function's page gets the values, so its frame's size changes nothing. The orb's window keeps 1 px.

The frames and the opaque panels depart from the mockups.

## Consequences

- From 1,152 to 1,296 px of width, Sources and Activity cover the outer rings of the central core instead of showing them through. Under 1,152 px and under 1005 px of height, the panels keep their text size, narrow to 264 px past the function bar, and the core shrinks to fit between them.
- Under 720 px of height, the answer shows two lines, so the panels have 206 px at 960 × 600; past it they scroll inside their frame.
- The full screen writes an answer at 28 px (21 px when long) and keeps 327 px under the core at 1440 × 900, which is drawn a little smaller.

## Considered and rejected

- **Brackets**: they say nothing a cut corner does not, and the buttons and cards are already chamfered.
- **A `Frame.svelte` component**: the framed surfaces are a `section`, a `nav` and two `dialog`s; a class fits each as it is.
- **Sizes in `vw` or `cqw`**: a function's page would measure them on its own frame.
- **Targets of 44 px** (WCAG 2.5.5, level AAA): the mockup's 40 and 32 px stay over the 24 px of level AA.
- **Keeping the glass**: the core and the backdrop showed through the text of the panels.
