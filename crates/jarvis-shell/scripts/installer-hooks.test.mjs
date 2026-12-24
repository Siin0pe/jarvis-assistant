import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { shippedPlugins } from '../../../.github/scripts/plugins-bundle.mjs';

const tauri = new URL('../src-tauri/', import.meta.url);
const nsis = JSON.parse(readFileSync(new URL('tauri.conf.json', tauri), 'utf8')).bundle.windows.nsis;
const hooks = readFileSync(new URL(nsis.installerHooks, tauri), 'utf8');
const paths = readFileSync(new URL('../../jarvis-storage/src/paths.rs', import.meta.url), 'utf8');
const shell = readFileSync(new URL('Cargo.toml', tauri), 'utf8');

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

for (const hook of ['NSIS_HOOK_PREINSTALL', 'NSIS_HOOK_PREUNINSTALL']) {
  test(`${hook} deletes every program of Jarvis once its processes are stopped`, () => {
    const lines = macro(hook).trim().split('\n').map((line) => line.trim());
    assert.equal(lines.indexOf('!insertmacro JARVIS_DELETE_PROGRAMS'), 1);
  });
}

test('the programs deleted are those in the folder named after Jarvis, never the data', () => {
  const deleted = [...macro('JARVIS_DELETE_PROGRAMS').matchAll(/Delete "([^"]+)"/g)].map((match) => match[1]);
  assert.deepEqual(deleted, ['$INSTDIR\\jarvis-*.exe']);
});

test('every program the installer ships has a name the deletion matches', async () => {
  const main = /^name = "([^"]+)"/m.exec(shell);
  assert.ok(main, "the shell's package names Jarvis's program");
  const programs = [main[1], ...(await shippedPlugins()).flatMap((plugin) => plugin.programs)];
  for (const program of programs) {
    assert.match(program, /^jarvis-/, `${program}.exe is deleted on update and uninstallation`);
  }
});

test('the processes are stopped Jarvis first, then by their program in the installation folder', () => {
  const stop = macro('JARVIS_STOP_INSTALLATION_PROCESSES');
  const jarvis = stop.indexOf('!insertmacro CheckIfAppIsRunning "$INSTDIR\\${MAINBINARYNAME}.exe"');
  const sweep = stop.indexOf('QueryFullProcessImageNameW');
  assert.ok(jarvis >= 0, 'Tauri stops Jarvis');
  assert.ok(sweep > jarvis, 'the rest is stopped after Jarvis');
  assert.match(stop, /GetCurrentProcessId/, 'the uninstaller never stops itself');
});

test("each of Tauri's checks of a running Jarvis comes right after the wait for its program", () => {
  const wait = '!insertmacro JARVIS_WAIT_PROGRAM_FREE';
  const lines = (name) =>
    macro(name)
      .split('\n')
      .map((line) => line.trim())
      .filter((line) => line !== '' && !line.startsWith(';'));
  const stop = lines('JARVIS_STOP_INSTALLATION_PROCESSES');
  assert.equal(stop[0], wait);
  assert.match(stop[1], /^!insertmacro CheckIfAppIsRunning /);
  // Tauri runs the same check again once a hook ends.
  for (const hook of ['NSIS_HOOK_PREINSTALL', 'NSIS_HOOK_PREUNINSTALL']) {
    assert.equal(lines(hook).at(-1), wait, hook);
  }
});

test('deleting the data deletes the folder Jarvis keeps its data in', () => {
  const folder = /const APP_FOLDER: &str = "([^"]+)";/.exec(paths);
  assert.ok(folder, 'APP_FOLDER is read from jarvis-storage');
  const deleted = [...macro('NSIS_HOOK_POSTUNINSTALL').matchAll(/RMDir \/r "\$LOCALAPPDATA\\([^"]+)"/g)];
  assert.deepEqual(deleted.map((match) => match[1]), [folder[1]]);
});

test('deleting the data reads the models pointer first and removes only its Jarvis folder', () => {
  const folder = /const APP_FOLDER: &str = "([^"]+)";/.exec(paths);
  const pointer = /pub const MODELS_FOLDER_FILE: &str = "([^"]+)";/.exec(paths);
  assert.ok(folder, 'APP_FOLDER is read from jarvis-storage');
  assert.ok(pointer, 'MODELS_FOLDER_FILE is read from jarvis-storage');
  const uninstall = macro('NSIS_HOOK_POSTUNINSTALL');
  const chosen = macro('JARVIS_DELETE_CHOSEN_MODELS');
  const inserted = uninstall.indexOf('!insertmacro JARVIS_DELETE_CHOSEN_MODELS');
  const data = uninstall.indexOf(`RMDir /r "$LOCALAPPDATA\\${folder[1]}"`);
  assert.ok(inserted >= 0 && inserted < data, 'the pointer is read before the data folder goes');
  assert.ok(
    chosen.includes(`FileOpen $3 "$LOCALAPPDATA\\${folder[1]}\\${pointer[1]}" r`),
    'the pointer is opened in the data folder',
  );
  assert.match(chosen, /FileReadUTF16LE \$3 \$0/, 'the pointer is UTF-16LE');
  const trimmed = chosen.indexOf('${TrimNewLines} "$0" $0');
  assert.ok(
    trimmed > chosen.indexOf('FileReadUTF16LE') && trimmed < chosen.indexOf('StrCpy $1 $0 "" -14'),
    'the line end is taken off before the path is compared',
  );
  assert.ok(
    chosen.includes('StrCpy $2 $0 1 2') &&
      chosen.includes('${If} $2 != "\\\\"'),
    'a drive path needs its root separator after the colon',
  );
  assert.ok(chosen.includes('${If} $1 == "\\Jarvis\\models"'), 'only a Jarvis/models pointer is used');
  assert.deepEqual([...chosen.matchAll(/RMDir \/r "([^"]+)"/g)].map((m) => m[1]), ['$0']);
  assert.deepEqual([...chosen.matchAll(/\bRMDir "([^"]+)"/g)].map((m) => m[1]), ['$1']);
});
