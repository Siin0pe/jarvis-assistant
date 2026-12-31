# ADR-0163: One visual signature, four frames

- Status: Proposed
- Date: 2026-12-26, sizes amended 2026-12-30, frames amended 2026-12-31
- Ticket: JAR-341, JAR-821, JAR-834

## Context

The mockups frame the same cards in two ways, corner brackets and cut corners, and let the backdrop through the panels (55 % glass in the dark theme, 70 % in the light one). They also write text in thirteen sizes, seven of them about 1 px apart, and space with nineteen steps.

## Decision

1. **Four frames, the validated mockup's**, each a class of `design/base.css`; no component draws its own. Glass (`.frame-glass`) with corner brackets (`.bracketed`): Activity, Sources and, with two brackets, the function bar. Window (`.frame-window`), opaque with a shadow, bracketed where the mockup gives it an eyebrow: functions and results. Line (`.frame-line`), an opaque ground and a hairline: messages, the reply bubble, the waiting line, the orb's menu, attachments. Cut (`.frame-cut`), two corners of 12 px cut: the approval card, edged in amber, and the shortcuts' help.
2. **Glass only where the mockup shows it.** Every other ground is opaque (`--panel-solid`). A panel the central core's rings reach behind, on a window too narrow for them, is opaque too (`fullscreen/stage.ts`), so text on glass keeps 4.5:1 (`contrast.test.mjs`). Buttons keep their 6 px chamfer. In forced colors every frame keeps an edge.
3. **The sizes are those of the validated mockup, at 1440 × 900**: five text sizes (12, 14, 17, 21, 28 px, floors 12, 13, 15, 18, 23), seven spaces (4, 8, 12, 16, 24, 32, 48), margins of 56 and 36, click targets of 40 and 32 px (floors 34 and 28) and 24 px for a link in a text, icons of 18 and 14 px; held by `design/scale.test.ts`.
4. **They follow one unit, `--p`**, that the HUD computes from its window and writes in px (`design/scale.ts`): 1 at 1440 × 900, 1.067 at 1920 × 1080, 0.944 at 1280 × 800, 0.833 at 960 × 600. A function's page gets the values, so its frame's size changes nothing. The orb's window keeps 1 px.

## Consequences

- Under 1,280 px of width, where Sources and Activity cover the outer rings of the central core, they take the opaque ground. Under 1,152 px and under 1005 px of height, the panels keep their text size, narrow to 264 px past the function bar, and the core shrinks to fit between them.
- Under 720 px of height, the answer shows two lines, so the panels have 206 px at 960 × 600; past it they scroll inside their frame.
- The full screen writes an answer at 28 px (21 px when long) and keeps 327 px under the core at 1440 × 900, which is drawn a little smaller.

## Considered and rejected

- **The chamfer alone, every panel opaque** (the first version of this decision): the user's validated mockup shows the glass and the brackets (2026-12-30).
- **A `Frame.svelte` component**: the framed surfaces are a `section`, a `nav`, `div`s and `dialog`s; a class fits each as it is. `ui/Card.svelte` is the line frame of a message, not of every frame.
- **Sizes in `vw` or `cqw`**: a function's page would measure them on its own frame.
- **Targets of 44 px** (WCAG 2.5.5, level AAA): the mockup's 40 and 32 px stay over the 24 px of level AA.
- **A more opaque glass over the core**: at the alpha a ring line behind the text asks for (about 0.8 in the dark theme), the panels no longer look like the mockup's.
- **A backdrop blur**: it costs a composited layer over an animated canvas, and the mockup has none.
