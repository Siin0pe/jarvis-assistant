import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import {
  HEADER,
  SIDEBAR,
  bmpHeader,
  decodePng,
  headerImage,
  sidebarImage,
} from './installer-images.mjs';

const tauri = new URL('../src-tauri/', import.meta.url);
const nsis = JSON.parse(readFileSync(new URL('tauri.conf.json', tauri), 'utf8')).bundle.windows.nsis;
const read = (path) => readFileSync(new URL(path, tauri));

test('the installer and its uninstaller carry the app icon', () => {
  assert.equal(nsis.installerIcon, 'icons/icon.ico');
  assert.equal(nsis.uninstallerIcon, 'icons/icon.ico');
  assert.ok(read(nsis.installerIcon).length > 0);
});

for (const [key, size] of [['headerImage', HEADER], ['sidebarImage', SIDEBAR]]) {
  test(`${key} is a 24-bit uncompressed BMP at the size NSIS recommends`, () => {
    assert.ok(nsis[key], `bundle > windows > nsis > ${key} is set`);
    assert.deepEqual(bmpHeader(read(nsis[key])), { ...size, bitsPerPixel: 24, compression: 0 });
  });
}

test('the images in the repository are the ones the app icon gives', () => {
  const icon = decodePng(read('icons/icon.png'));
  assert.ok(read(nsis.headerImage).equals(headerImage(icon)), 'run node scripts/installer-images.mjs');
  assert.ok(read(nsis.sidebarImage).equals(sidebarImage(icon)), 'run node scripts/installer-images.mjs');
});

test('a PNG other than 8-bit RGBA is refused', () => {
  const png = Buffer.from(read('icons/icon.png'));
  png[8 + 8 + 9] = 2;
  assert.throws(() => decodePng(png), /8-bit RGBA/);
});
