// The NSIS installer's header and sidebar images, drawn from the app icon.
//
// Tauri 2 passes `bundle > windows > nsis > headerImage` and `sidebarImage` to NSIS
// Modern UI 2 as `MUI_HEADERIMAGE_BITMAP` (150 × 57) and `MUI_WELCOMEFINISHPAGE_BITMAP`
// (164 × 314), bitmap files at the sizes both documents recommend:
// https://v2.tauri.app/reference/config/#nsisconfig and
// https://nsis.sourceforge.io/Docs/Modern%20UI%202/Readme.html.
// The images are 24-bit BMP, with no alpha: a format every Windows version loads.
//
// `node scripts/installer-images.mjs` from `crates/jarvis-shell` rewrites both files from
// `src-tauri/icons/icon.png`. Node only: the PNG is read with `node:zlib`.

import { readFileSync, writeFileSync } from 'node:fs';
import { inflateSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';

import { isEntry } from "../../../.github/scripts/support/entry.mjs";

export const HEADER = { width: 150, height: 57 };
export const SIDEBAR = { width: 164, height: 314 };

/** White, the background of the Modern UI header the image sits in. */
const HEADER_BACKGROUND = [255, 255, 255];
/** The icon's own background gradient (`icon.svg`), from the top of the sidebar down. */
const SIDEBAR_TOP = [0x0b, 0x2a, 0x38];
const SIDEBAR_BOTTOM = [0x03, 0x08, 0x0c];

/**
 * Decodes an 8-bit RGBA, non-interlaced PNG, the format `tauri icon` writes.
 * Any other PNG is refused rather than read wrong.
 */
export function decodePng(bytes) {
  const signature = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
  if (!signature.every((b, i) => bytes[i] === b)) throw new Error('not a PNG file');
  let offset = 8;
  let width = 0;
  let height = 0;
  const data = [];
  while (offset < bytes.length) {
    const length = bytes.readUInt32BE(offset);
    const type = bytes.toString('latin1', offset + 4, offset + 8);
    const body = bytes.subarray(offset + 8, offset + 8 + length);
    if (type === 'IHDR') {
      width = body.readUInt32BE(0);
      height = body.readUInt32BE(4);
      const [depth, colour, , , interlace] = body.subarray(8, 13);
      if (depth !== 8 || colour !== 6 || interlace !== 0) {
        throw new Error(`PNG must be 8-bit RGBA, non-interlaced (depth ${depth}, colour ${colour}, interlace ${interlace})`);
      }
    } else if (type === 'IDAT') {
      data.push(body);
    } else if (type === 'IEND') {
      break;
    }
    offset += 12 + length;
  }
  if (width === 0) throw new Error('PNG has no IHDR chunk');
  const raw = inflateSync(Buffer.concat(data));
  const stride = width * 4;
  const pixels = Buffer.alloc(stride * height);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (stride + 1)];
    const line = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1));
    for (let x = 0; x < stride; x++) {
      const a = x >= 4 ? pixels[y * stride + x - 4] : 0;
      const b = y > 0 ? pixels[(y - 1) * stride + x] : 0;
      const c = x >= 4 && y > 0 ? pixels[(y - 1) * stride + x - 4] : 0;
      let predictor;
      switch (filter) {
        case 0: predictor = 0; break;
        case 1: predictor = a; break;
        case 2: predictor = b; break;
        case 3: predictor = (a + b) >> 1; break;
        case 4: {
          const p = a + b - c;
          const pa = Math.abs(p - a);
          const pb = Math.abs(p - b);
          const pc = Math.abs(p - c);
          predictor = pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
          break;
        }
        default: throw new Error(`PNG line ${y} has unknown filter ${filter}`);
      }
      pixels[y * stride + x] = (line[x] + predictor) & 0xff;
    }
  }
  return { width, height, pixels };
}

/** Scales an RGBA image down to `size` × `size` by area average, alpha-weighted. */
function scaleDown(image, size) {
  const out = new Float64Array(size * size * 4);
  const ratio = image.width / size;
  for (let oy = 0; oy < size; oy++) {
    for (let ox = 0; ox < size; ox++) {
      const sum = [0, 0, 0, 0];
      let area = 0;
      const y0 = oy * ratio;
      const x0 = ox * ratio;
      for (let sy = Math.floor(y0); sy < Math.ceil(y0 + ratio); sy++) {
        const wy = Math.min(sy + 1, y0 + ratio) - Math.max(sy, y0);
        for (let sx = Math.floor(x0); sx < Math.ceil(x0 + ratio); sx++) {
          const w = wy * (Math.min(sx + 1, x0 + ratio) - Math.max(sx, x0));
          const i = (sy * image.width + sx) * 4;
          const alpha = image.pixels[i + 3] / 255;
          for (let k = 0; k < 3; k++) sum[k] += image.pixels[i + k] * alpha * w;
          sum[3] += alpha * w;
          area += w;
        }
      }
      const o = (oy * size + ox) * 4;
      for (let k = 0; k < 3; k++) out[o + k] = sum[3] > 0 ? sum[k] / sum[3] : 0;
      out[o + 3] = sum[3] / area;
    }
  }
  return { size, pixels: out };
}

/** An RGB canvas filled by `background(y)`, the icon laid over it at (`left`, `top`). */
function compose({ width, height }, background, icon, left, top) {
  const rgb = new Uint8Array(width * height * 3);
  for (let y = 0; y < height; y++) {
    const fill = background(y);
    for (let x = 0; x < width; x++) {
      const o = (y * width + x) * 3;
      const ix = x - left;
      const iy = y - top;
      const inside = ix >= 0 && iy >= 0 && ix < icon.size && iy < icon.size;
      const i = inside ? (iy * icon.size + ix) * 4 : -1;
      const alpha = inside ? icon.pixels[i + 3] : 0;
      for (let k = 0; k < 3; k++) {
        const value = inside ? icon.pixels[i + k] * alpha + fill[k] * (1 - alpha) : fill[k];
        rgb[o + k] = Math.round(value);
      }
    }
  }
  return { width, height, rgb };
}

/** Encodes an RGB image as a bottom-up, 24-bit, uncompressed BMP (BITMAPINFOHEADER). */
export function encodeBmp({ width, height, rgb }) {
  const stride = Math.ceil((width * 3) / 4) * 4;
  const size = 54 + stride * height;
  const bmp = Buffer.alloc(size);
  bmp.write('BM', 0, 'latin1');
  bmp.writeUInt32LE(size, 2);
  bmp.writeUInt32LE(54, 10);
  bmp.writeUInt32LE(40, 14);
  bmp.writeInt32LE(width, 18);
  bmp.writeInt32LE(height, 22);
  bmp.writeUInt16LE(1, 26);
  bmp.writeUInt16LE(24, 28);
  bmp.writeUInt32LE(stride * height, 34);
  bmp.writeInt32LE(2835, 38);
  bmp.writeInt32LE(2835, 42);
  for (let y = 0; y < height; y++) {
    const row = 54 + (height - 1 - y) * stride;
    for (let x = 0; x < width; x++) {
      const i = (y * width + x) * 3;
      bmp[row + x * 3] = rgb[i + 2];
      bmp[row + x * 3 + 1] = rgb[i + 1];
      bmp[row + x * 3 + 2] = rgb[i];
    }
  }
  return bmp;
}

/** Reads the size and bit depth of a BMP file's BITMAPINFOHEADER. */
export function bmpHeader(bytes) {
  if (bytes.toString('latin1', 0, 2) !== 'BM') throw new Error('not a BMP file');
  return {
    width: bytes.readInt32LE(18),
    height: Math.abs(bytes.readInt32LE(22)),
    bitsPerPixel: bytes.readUInt16LE(28),
    compression: bytes.readUInt32LE(30),
  };
}

/** The header image: the icon at the left of a white strip, 4 px from its edges. */
export function headerImage(icon) {
  const margin = 4;
  const scaled = scaleDown(icon, HEADER.height - 2 * margin);
  return encodeBmp(compose(HEADER, () => HEADER_BACKGROUND, scaled, margin, margin));
}

/** The sidebar image: the icon centred in the upper part of the icon's dark gradient. */
export function sidebarImage(icon) {
  const size = 120;
  const scaled = scaleDown(icon, size);
  const gradient = (y) => {
    const t = y / (SIDEBAR.height - 1);
    return SIDEBAR_TOP.map((top, k) => top + (SIDEBAR_BOTTOM[k] - top) * t);
  };
  const left = Math.round((SIDEBAR.width - size) / 2);
  return encodeBmp(compose(SIDEBAR, gradient, scaled, left, 56));
}

if (isEntry(import.meta.url)) {
  const icons = new URL('../src-tauri/icons/', import.meta.url);
  const icon = decodePng(readFileSync(new URL('icon.png', icons)));
  writeFileSync(new URL('installer-header.bmp', icons), headerImage(icon));
  writeFileSync(new URL('installer-sidebar.bmp', icons), sidebarImage(icon));
}
