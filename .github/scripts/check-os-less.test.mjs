// Tests of check-os-less.mjs: what a system cfg is, and where it is allowed
// (docs/rules/code.md, « Code rules »: OS-specific code sits behind a trait, in a
// per-system module; business code never names a system).

import assert from "node:assert/strict";
import test from "node:test";

import { findSystemCfgs, problems, scanFile } from "./check-os-less.mjs";

/** The expressions of the system cfgs `findSystemCfgs` finds in `source`. */
function expressions(source) {
  return findSystemCfgs(source).map((cfg) => cfg.expression);
}

test("finds an attribute, a cfg_attr and a cfg! macro", () => {
  assert.deepEqual(expressions("#[cfg(windows)]\nfn a() {}"), ["windows"]);
  assert.deepEqual(expressions('#[cfg_attr(target_os = "linux", derive(Clone))]\nstruct S;'), [
    'target_os = "linux", derive(Clone)',
  ]);
  assert.deepEqual(expressions("fn a() { cfg!(unix) }"), ["unix"]);
  assert.deepEqual(expressions("fn a() { cfg ! (not(windows)) }"), ["not(windows)"]);
});

test("does not count a cfg in a comment or a string", () => {
  const source = [
    "// #[cfg(windows)] in a line comment",
    "/// #[cfg(unix)] in a doc comment",
    "/* #[cfg(target_os = \"macos\")] in a block comment */",
    'fn a() -> &\'static str { "cfg(windows)" }',
    'fn b() -> &\'static str { r#"#[cfg(unix)]"# }',
    "fn c() -> char { '{' }",
  ].join("\n");
  assert.deepEqual(expressions(source), []);
});

test("target_arch is not an OS cfg", () => {
  assert.deepEqual(expressions('#[cfg(target_arch = "x86_64")]\nfn a() {}'), []);
});

test("a file under tests/ is test code, whatever its cfg", () => {
  const source = "#[cfg(windows)]\nfn a() {}";
  assert.deepEqual(scanFile("crates/jarvis-process/tests/spawn.rs", source).violations, []);
  assert.deepEqual(scanFile("crates/jarvis-process/tests.rs", source).violations, []);
  assert.deepEqual(scanFile("crates/x/src/model_tests.rs", source).violations, []);
});

test("a cfg inside a #[cfg(test)] module is test code", () => {
  const source = [
    "#[cfg(test)]",
    "mod tests {",
    "    #[cfg(unix)]",
    "    #[test]",
    "    fn a_link() {}",
    "}",
  ].join("\n");
  assert.deepEqual(scanFile("plugins/files/src/look.rs", source).violations, []);
});

test("a #[cfg(all(test, target_os = \"linux\"))] module is a test module", () => {
  const source = [
    '#[cfg(all(test, target_os = "linux"))]',
    "mod tests {",
    '    fn a() { let _ = cfg!(target_os = "linux"); }',
    "}",
  ].join("\n");
  assert.deepEqual(scanFile("crates/jarvis-shell/src-tauri/src/gpu.rs", source).violations, []);
});

test("a cfg on a module declaration or its re-export is the seam ADR-0014 asks for", () => {
  const source = [
    "#[cfg(windows)]",
    "mod windows;",
    "#[cfg(not(windows))]",
    "mod unsupported;",
    "#[cfg(windows)]",
    "pub(crate) use windows::SystemThing;",
    "#[cfg(not(windows))]",
    "pub(crate) use unsupported::SystemThing;",
    '#[cfg(target_os = "macos")]',
    '#[path = "priority/macos.rs"]',
    "#[expect(unsafe_code, reason = \"the QoS call has no safe wrapper\")]",
    "mod system;",
  ].join("\n");
  assert.deepEqual(scanFile("plugins/screen/src/capture.rs", source).violations, []);
});

test("a cfg on a function or a let statement is a violation, with its line", () => {
  const source = [
    "#[cfg(unix)]",
    "fn temporary() {}",
    "#[cfg(not(unix))]",
    "fn temporary() {}",
    "#[cfg(target_os = \"linux\")]",
    "let appimage = env.appimage;",
  ].join("\n");
  assert.deepEqual(
    scanFile("plugins/files/src/change.rs", source).violations.map(({ line, expression }) => [line, expression]),
    [
      [1, "unix"],
      [3, "not(unix)"],
      [5, 'target_os = "linux"'],
    ],
  );
});

test("a per-system file may name its system", () => {
  const source = '#[cfg(target_os = "linux")]\nfn nice() {}';
  assert.deepEqual(scanFile("crates/jarvis-shell/src-tauri/src/gpu/linux.rs", source).violations, []);
  assert.deepEqual(scanFile("crates/jarvis-voice/src/priority/windows.rs", source).violations, []);
  assert.deepEqual(scanFile("crates/jarvis-process/src/unix.rs", source).violations, []);
});

test("an ALLOWED entry excuses a file, a PENDING one too", () => {
  const files = [{ path: "a.rs", source: "#[cfg(windows)]\nfn a() {}" }];
  const allow = [{ path: "a.rs", reason: "agreed" }];
  assert.deepEqual(problems(files, allow, []), []);
  assert.deepEqual(problems(files, [], allow), []);
});

test("an entry that no longer matches a violation is reported", () => {
  const files = [{ path: "short.rs", source: "fn a() {}" }];
  const stale = [{ path: "short.rs", reason: "split since" }];
  assert.deepEqual(problems(files, stale, []), [
    "short.rs: listed in ALLOWED but no system cfg outside a per-system module: remove the entry",
  ]);
  assert.deepEqual(problems(files, [], stale), [
    "short.rs: listed in PENDING but no system cfg outside a per-system module: remove the entry",
  ]);
});

test("an entry for a file that is gone is reported", () => {
  const gone = [{ path: "gone.rs", reason: "removed since" }];
  assert.deepEqual(problems([], gone, []), [
    "gone.rs: listed in ALLOWED but the file is gone: remove the entry",
  ]);
});

test("a violation outside every entry is reported with what to do", () => {
  const files = [{ path: "crates/x/src/business.rs", source: "#[cfg(windows)]\nfn a() {}" }];
  const found = problems(files, [], []);
  assert.equal(found.length, 1);
  assert.match(found[0], /^crates\/x\/src\/business\.rs:1: system cfg `windows`/);
  assert.match(found[0], /docs\/rules\/code\.md/);
});

test("target_family and a macos folder are system names too", () => {
  assert.deepEqual(expressions('#[cfg(target_family = "windows")]\nfn a() {}'), [
    'target_family = "windows"',
  ]);
  assert.deepEqual(scanFile("crates/x/src/priority/macos/qos.rs", "#[cfg(unix)]\nfn a() {}").violations, []);
  assert.deepEqual(scanFile("crates/x/src/macos.rs", "#[cfg(unix)]\nfn a() {}").violations, []);
});

test("a system name read from the whole predicate, not only its first word", () => {
  assert.deepEqual(expressions("#[cfg(all(not(debug_assertions), windows))]\nfn a() {}"), [
    "all(not(debug_assertions), windows)",
  ]);
  assert.deepEqual(expressions("#[cfg_attr(all(not(windows), unix), derive(Clone))]\nstruct S;"), [
    "all(not(windows), unix), derive(Clone)",
  ]);
});

test("a system module written inline is a violation, not a seam", () => {
  const source = [
    "#[cfg(windows)]",
    "mod system {",
    "    pub fn folders() {}",
    "}",
    "#[cfg(windows)]",
    "pub(crate) mod other { fn f() {} }",
  ].join("\n");
  assert.deepEqual(
    scanFile("crates/x/src/paths.rs", source).violations.map(({ line }) => line),
    [1, 5],
  );
  // The same module in its own file is the seam.
  const seam = "#[cfg(windows)]\nmod windows;\n#[cfg(windows)]\nuse self::windows as system;";
  assert.deepEqual(scanFile("crates/x/src/paths.rs", seam).violations, []);
});

test("an inline test module that names a system is still test code", () => {
  const source = '#[cfg(all(test, target_os = "linux"))]\nmod tests {\n    fn a() {}\n}';
  assert.deepEqual(scanFile("crates/x/src/gpu.rs", source).violations, []);
});
