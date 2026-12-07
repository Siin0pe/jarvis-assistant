const REDUCED_MOTION = "(prefers-reduced-motion: reduce)";

/**
 * The duration to give a Svelte transition or a Web Animation: `ms`, or 0 when
 * the user asked for less motion (ENF-07). The global CSS rule of `base.css`
 * stops CSS animations only; Svelte's `transition:`, `in:`, `out:` and
 * `animate:` run through `element.animate` and need this.
 */
export function motionMs(ms: number): number {
  return matchMedia(REDUCED_MOTION).matches ? 0 : ms;
}
