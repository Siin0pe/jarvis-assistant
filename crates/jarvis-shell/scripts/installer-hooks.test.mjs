import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const tauri = new URL('../src-tauri/', import.meta.url);
const nsis = JSON.parse(readFileSync(new URL('tauri.conf.json', tauri), 'utf8')).bundle.windows.nsis;
const hooks = readFileSync(new URL(nsis.installerHooks, tauri), 'utf8');
const paths = readFileSync(new URL('../../jarvis-storage/src/paths.rs', import.meta.url), 'utf8');

const macro = (name) => {
  const found = new RegExp(`^!macro ${name}\\b([\\s\\S]*?)^!macroend`, 'm').exec(hooks);
  assert.ok(found, `${name} is defined`);
  return found[1];
};

for (const hook of ['NSIS_HOOK_PREINSTALL', 'NSIS_HOOK_PREUNINSTALL']) {
  test(`${hook} stops the installation's processes before any file is touched`, () => {
    const first = macro(hook).trim().split('\n')[0].trim();
    assert.equal(first, '!insertmacro JARVIS_STOP_INSTALLATION_PROCESSES');
  });
}

test('the processes are stopped Jarvis first, then by their program in the installation folder', () => {
  const stop = macro('JARVIS_STOP_INSTALLATION_PROCESSES');
  const jarvis = stop.indexOf('!insertmacro CheckIfAppIsRunning "$INSTDIR\\${MAINBINARYNAME}.exe"');
  const sweep = stop.indexOf('QueryFullProcessImageNameW');
  assert.ok(jarvis >= 0, 'Tauri stops Jarvis');
  assert.ok(sweep > jarvis, 'the rest is stopped after Jarvis');
  assert.match(stop, /GetCurrentProcessId/, 'the uninstaller never stops itself');
});

test('deleting the data deletes the folder Jarvis keeps its data in', () => {
  const folder = /const APP_FOLDER: &str = "([^"]+)";/.exec(paths);
  assert.ok(folder, 'APP_FOLDER is read from jarvis-storage');
  const deleted = [...macro('NSIS_HOOK_POSTUNINSTALL').matchAll(/RMDir \/r "\$LOCALAPPDATA\\([^"]+)"/g)];
  assert.deepEqual(deleted.map((match) => match[1]), [folder[1]]);
});
