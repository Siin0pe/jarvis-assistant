// Image work for the capture bench, done in a blank Playwright page with a
// canvas: no native image library. The side-by-side montage, and
// the scaled pixels a GIF frame is encoded from.

import { BOARD_WIDTH } from "./list.mjs";

/** Space around and between the two images, and the title's band, in px. */
const MARGIN = 24;
const TITLE_BAND = 56;

/**
 * Sets the mockup's region on the left and the HUD's capture on the right,
 * at the same scale (the board's width stands for 1440 px), under a title.
 *
 * @param {import("playwright").Page} page A blank page.
 * @param {{ board: Buffer, crop: import("./list.mjs").Crop, hud: Buffer, title: string, screenWidth: number }} input
 * @returns {Promise<Buffer>} A PNG.
 */
export async function sideBySide(page, { board, crop, hud, title, screenWidth }) {
  const dataUrl = await page.evaluate(
    async ({ board, crop, hud, title, scale, margin, band }) => {
      const load = async (/** @type {string} */ src) => {
        const image = new Image();
        image.src = src;
        await image.decode();
        return image;
      };
      const [left, right] = await Promise.all([load(board), load(hud)]);
      if (crop.x + crop.width > left.naturalWidth || crop.y + crop.height > left.naturalHeight) {
        throw new Error(`mockup crop ${JSON.stringify(crop)} leaves its ${left.naturalWidth} × ${left.naturalHeight} board`);
      }
      const leftWidth = Math.round(crop.width * scale);
      const leftHeight = Math.round(crop.height * scale);
      const canvas = document.createElement("canvas");
      canvas.width = margin * 3 + leftWidth + right.naturalWidth;
      canvas.height = band + margin + Math.max(leftHeight, right.naturalHeight);
      const g = /** @type {CanvasRenderingContext2D} */ (canvas.getContext("2d"));
      g.fillStyle = "#11171c";
      g.fillRect(0, 0, canvas.width, canvas.height);
      g.fillStyle = "#e6f1f5";
      g.textBaseline = "middle";
      g.font = "600 22px sans-serif";
      g.fillText(title, margin, band / 2 + 4);
      g.font = "16px sans-serif";
      g.fillStyle = "#9fb4bd";
      g.textAlign = "right";
      g.fillText("Maquette", margin + leftWidth, band / 2 + 4);
      g.fillText("HUD", canvas.width - margin, band / 2 + 4);
      g.imageSmoothingQuality = "high";
      g.drawImage(left, crop.x, crop.y, crop.width, crop.height, margin, band, leftWidth, leftHeight);
      g.drawImage(right, margin * 2 + leftWidth, band);
      return canvas.toDataURL("image/png");
    },
    {
      board: pngUrl(board),
      crop,
      hud: pngUrl(hud),
      title,
      scale: screenWidth / BOARD_WIDTH,
      margin: MARGIN,
      band: TITLE_BAND,
    },
  );
  return Buffer.from(dataUrl.slice(dataUrl.indexOf(",") + 1), "base64");
}

/**
 * Sets two same-size captures side by side, the mockup on the left and the
 * HUD on the right, under a title naming the state, size and theme.
 *
 * @param {import("playwright").Page} page A blank page.
 * @param {{ left: Buffer, right: Buffer, title: string }} input
 * @returns {Promise<Buffer>} A PNG.
 */
export async function sideBySideCaptures(page, { left, right, title }) {
  const dataUrl = await page.evaluate(
    async ({ left, right, title, margin, band }) => {
      const load = async (/** @type {string} */ src) => {
        const image = new Image();
        image.src = src;
        await image.decode();
        return image;
      };
      const [a, b] = await Promise.all([load(left), load(right)]);
      const width = Math.max(a.naturalWidth, b.naturalWidth);
      const height = Math.max(a.naturalHeight, b.naturalHeight);
      const canvas = document.createElement("canvas");
      canvas.width = margin * 3 + width + b.naturalWidth;
      canvas.height = band + margin + height;
      const g = /** @type {CanvasRenderingContext2D} */ (canvas.getContext("2d"));
      g.fillStyle = "#11171c";
      g.fillRect(0, 0, canvas.width, canvas.height);
      g.fillStyle = "#e6f1f5";
      g.textBaseline = "middle";
      g.font = "600 22px sans-serif";
      g.fillText(title, margin, band / 2 + 4);
      g.font = "16px sans-serif";
      g.fillStyle = "#9fb4bd";
      g.textAlign = "right";
      g.fillText("Mockup", margin + a.naturalWidth, band / 2 + 4);
      g.fillText("HUD", canvas.width - margin, band / 2 + 4);
      g.drawImage(a, margin, band);
      g.drawImage(b, margin * 2 + width, band);
      return canvas.toDataURL("image/png");
    },
    {
      left: pngUrl(left),
      right: pngUrl(right),
      title,
      margin: MARGIN,
      band: TITLE_BAND,
    },
  );
  return Buffer.from(dataUrl.slice(dataUrl.indexOf(",") + 1), "base64");
}

/**
 * The RGBA pixels of a PNG scaled to `width` (height in proportion).
 *
 * @param {import("playwright").Page} page A blank page.
 * @param {Buffer} png
 * @param {number} width
 * @returns {Promise<{ width: number, height: number, rgba: Uint8Array }>}
 */
export async function scaledPixels(page, png, width) {
  const { height, base64 } = await page.evaluate(
    async ({ src, width }) => {
      const image = new Image();
      image.src = src;
      await image.decode();
      const height = Math.round((image.naturalHeight * width) / image.naturalWidth);
      const canvas = document.createElement("canvas");
      canvas.width = width;
      canvas.height = height;
      const g = /** @type {CanvasRenderingContext2D} */ (canvas.getContext("2d"));
      g.imageSmoothingQuality = "high";
      g.drawImage(image, 0, 0, width, height);
      const bytes = g.getImageData(0, 0, width, height).data;
      // In chunks: one `String.fromCharCode(...bytes)` overflows the stack.
      let text = "";
      for (let i = 0; i < bytes.length; i += 0x8000) {
        text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
      }
      return { height, base64: btoa(text) };
    },
    { src: pngUrl(png), width },
  );
  return { width, height, rgba: new Uint8Array(Buffer.from(base64, "base64")) };
}

/** @param {Buffer} png */
function pngUrl(png) {
  return `data:image/png;base64,${png.toString("base64")}`;
}
