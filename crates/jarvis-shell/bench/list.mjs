// The capture bench's rules on its list (JAR-134): what an entry may ask
// for, the instants of an animation's frames, and the width of a GIF that
// must fit its size budget. Pure functions, tested by `list.test.mjs`.

/** Every capture is taken at this size unless its entry gives another. */
export const DEFAULT_VIEWPORT = Object.freeze({ width: 1440, height: 900 });

/** A board of `docs/design/mockups/` is a 1440 × 900 screen drawn this wide. */
export const BOARD_WIDTH = 1223;

/** Animation limits (ticket JAR-134, HUD rules § 3). */
export const ANIMATION = Object.freeze({ minMs: 2000, maxMs: 6000, minFps: 15, maxFps: 30 });

/** A GIF is made narrower until it fits this many bytes (« about 5 MB »). */
export const GIF_BUDGET_BYTES = 5 * 1024 * 1024;

/** No GIF is made narrower than this: past it, the bench fails instead. */
export const GIF_MIN_WIDTH = 320;

/** The width a GIF starts at, before any reduction. */
export const GIF_START_WIDTH = 720;

/**
 * @typedef {object} Crop A region of a mockup board, in the board's pixels.
 * @property {string} board File name in `docs/design/mockups/`.
 * @property {number} x
 * @property {number} y
 * @property {number} width
 * @property {number} height
 *
 * @typedef {object} Animation Frames captured by stepping the demo clock.
 * @property {number} fromMs Demo time of the first frame (`&t=`).
 * @property {number} durationMs 2 to 6 s.
 * @property {number} fps 15 to 30.
 *
 * @typedef {object} Entry One capture of the list.
 * @property {string} name File name stem in `screens/`: lowercase, digits, `-`.
 * @property {string} title Shown above the side-by-side image.
 * @property {string} demo `?demo=` name: a fixture or a demo page.
 * @property {number} t Demo time of the still capture, in ms (`&t=`).
 * @property {Record<string, string>} [query] More demo parameters, such as a demo page's `fixture`.
 * @property {string[]} [flags] Demo switches added to the address, such as
 *   `sources` (`&sources`).
 * @property {{ width: number, height: number }} [viewport] Window size.
 * @property {Crop} [mockup] The mockup region this capture is compared with.
 * @property {Animation} [animation] Frames to assemble into a GIF.
 * @property {string[]} [tickets] Linear tickets the images are posted to.
 */

/**
 * Checks the list and returns it. Throws on the first entry that breaks a
 * rule, naming it, so a ticket's addition fails before any browser starts.
 *
 * @param {unknown} list
 * @returns {Entry[]}
 */
export function checkList(list) {
  if (!Array.isArray(list) || list.length === 0) throw new Error("the screen list is empty");
  const names = new Set();
  for (const entry of list) {
    const where = `screen ${JSON.stringify(entry?.name)}`;
    const fail = (/** @type {string} */ why) => {
      throw new Error(`${where}: ${why}`);
    };
    if (typeof entry !== "object" || entry === null) fail("is not an object");
    const known = ["name", "title", "demo", "t", "query", "flags", "viewport", "mockup", "animation", "tickets"];
    for (const key of Object.keys(entry)) if (!known.includes(key)) fail(`unknown field ${key}`);
    if (typeof entry.name !== "string" || !/^[a-z0-9-]+$/.test(entry.name)) fail("name must be lowercase letters, digits and -");
    if (names.has(entry.name)) fail("name is used twice");
    names.add(entry.name);
    if (typeof entry.title !== "string" || entry.title.trim() === "") fail("title is missing");
    if (typeof entry.demo !== "string" || !/^[a-z0-9_]+$/.test(entry.demo)) fail("demo must be a fixture or page name");
    if (!isMs(entry.t)) fail("t must be a whole number of ms, 0 or more (a still capture is taken at a fixed instant)");
    if (entry.query !== undefined) {
      if (typeof entry.query !== "object" || entry.query === null) fail("query must be an object");
      for (const [key, value] of Object.entries(entry.query)) {
        if (["demo", "t"].includes(key)) fail(`query.${key} is set by the bench`);
        if (!/^[a-z]+$/.test(key) || typeof value !== "string" || !/^[a-z0-9_]+$/.test(value)) fail("query holds lowercase names and values");
      }
    }
    if (entry.flags !== undefined) {
      if (!Array.isArray(entry.flags) || !entry.flags.every((/** @type {unknown} */ f) => typeof f === "string" && /^[a-z]+$/.test(f))) {
        fail("flags must be lowercase words such as sources");
      }
    }
    if (entry.viewport !== undefined) {
      if (typeof entry.viewport !== "object" || entry.viewport === null) fail("viewport must be an object");
      const { width, height } = entry.viewport;
      if (!isSize(width) || !isSize(height)) fail("viewport needs a positive width and height");
    }
    if (entry.mockup !== undefined) {
      if (typeof entry.mockup !== "object" || entry.mockup === null) fail("mockup must be an object");
      const { board, x, y, width, height } = entry.mockup;
      if (typeof board !== "string" || !/^[0-9a-z-]+\.png$/.test(board)) fail("mockup.board must be a PNG of docs/design/mockups/");
      if (!isMs(x) || !isMs(y) || !isSize(width) || !isSize(height)) fail("mockup needs x, y, width and height in board pixels");
    }
    if (entry.animation !== undefined) {
      if (typeof entry.animation !== "object" || entry.animation === null) fail("animation must be an object");
      const { fromMs, durationMs, fps } = entry.animation;
      if (!isMs(fromMs)) fail("animation.fromMs must be a whole number of ms, 0 or more");
      if (!isMs(durationMs) || durationMs < ANIMATION.minMs || durationMs > ANIMATION.maxMs) fail("animation.durationMs must be 2000 to 6000");
      if (!Number.isInteger(fps) || fps < ANIMATION.minFps || fps > ANIMATION.maxFps) fail("animation.fps must be 15 to 30");
    }
    if (entry.tickets !== undefined) {
      if (!Array.isArray(entry.tickets) || !entry.tickets.every((/** @type {unknown} */ id) => typeof id === "string" && /^JAR-\d+$/.test(id))) {
        fail("tickets must be Linear ids such as JAR-134");
      }
    }
  }
  return /** @type {Entry[]} */ (list);
}

/**
 * The demo address of one instant of an entry.
 *
 * @param {Entry} entry
 * @param {number} t Demo time, in ms.
 */
export function demoPath(entry, t) {
  const more = Object.entries(entry.query ?? {}).map(([key, value]) => `&${key}=${value}`);
  const flags = (entry.flags ?? []).map((flag) => `&${flag}`).join("");
  return `/?demo=${entry.demo}${more.join("")}&t=${t}${flags}`;
}

/**
 * The demo time of each frame: `fps` per second over `durationMs`, the first
 * at `fromMs`, the last before its end. Rounded to the millisecond, as `&t=`
 * takes them.
 *
 * @param {Animation} animation
 * @returns {number[]}
 */
export function frameTimes({ fromMs, durationMs, fps }) {
  const count = Math.round((durationMs * fps) / 1000);
  return Array.from({ length: count }, (_, i) => fromMs + Math.round((i * 1000) / fps));
}

/**
 * The width to try after a GIF of `width` pixels weighed `bytes`: its size
 * goes with its area, so the width shrinks with the square root of the
 * excess, and 5 % more for the margin. `null` when it already fits.
 *
 * @param {number} bytes
 * @param {number} width
 * @param {number} [budget]
 * @returns {number | null}
 * @throws When the GIF would have to be narrower than {@link GIF_MIN_WIDTH}.
 */
export function nextGifWidth(bytes, width, budget = GIF_BUDGET_BYTES) {
  if (bytes <= budget) return null;
  const next = Math.floor(width * Math.sqrt(budget / bytes) * 0.95);
  if (next < GIF_MIN_WIDTH) {
    throw new Error(`a GIF of ${bytes} bytes at ${width} px would need to be narrower than ${GIF_MIN_WIDTH} px: shorten the animation or lower its fps`);
  }
  return next;
}

/**
 * @typedef {object} ManifestEntry What one entry produced (`screens/manifest.json`).
 * @property {string} name
 * @property {string[]} files File names in `screens/`.
 * @property {string[]} tickets
 */

/** @param {unknown} value */
function isMs(value) {
  return Number.isInteger(value) && /** @type {number} */ (value) >= 0;
}

/** @param {unknown} value */
function isSize(value) {
  return Number.isInteger(value) && /** @type {number} */ (value) > 0;
}
