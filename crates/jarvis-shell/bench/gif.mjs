// Assembles an animation's frames into a GIF with `gifenc` (MIT, pure
// JavaScript, no dependency), narrowing it until it fits the budget
// (JAR-134).

import gifenc from "gifenc";

import { scaledPixels } from "./compose.mjs";
import { GIF_START_WIDTH, nextGifWidth } from "./list.mjs";

const { GIFEncoder, quantize, applyPalette } = gifenc;

/**
 * Encodes PNG frames, shown `1000 / fps` ms each and looping, at the widest
 * width from {@link GIF_START_WIDTH} down that fits the budget.
 *
 * @param {import("playwright").Page} page A blank page, to scale the frames.
 * @param {Buffer[]} frames PNG captures, in order.
 * @param {number} fps
 * @returns {Promise<{ gif: Uint8Array, width: number }>}
 * @throws When even the narrowest GIF allowed is too heavy.
 */
export async function encodeGif(page, frames, fps) {
  /** @type {number | null} */
  let width = GIF_START_WIDTH;
  for (;;) {
    const gif = await encodeAt(page, frames, fps, width);
    const next = nextGifWidth(gif.byteLength, width);
    if (next === null) return { gif, width };
    width = next;
  }
}

/**
 * @param {import("playwright").Page} page
 * @param {Buffer[]} frames
 * @param {number} fps
 * @param {number} width
 */
async function encodeAt(page, frames, fps, width) {
  const encoder = GIFEncoder();
  const delay = Math.round(1000 / fps);
  for (const frame of frames) {
    const { height, rgba } = await scaledPixels(page, frame, width);
    // One palette per frame: a HUD frame holds few colors, and a shared
    // palette would band the glows of the frames it was not built from.
    const palette = quantize(rgba, 256);
    encoder.writeFrame(applyPalette(rgba, palette), width, height, { palette, delay });
  }
  encoder.finish();
  return encoder.bytes();
}
