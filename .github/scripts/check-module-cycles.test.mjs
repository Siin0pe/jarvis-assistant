import assert from "node:assert/strict";
import test from "node:test";

import { checkCycles, findCycles, graphGap, isAllowed, moduleTargets, parseUses, unusedAllowed, versionGap } from "./check-module-cycles.mjs";

const DOT = `
digraph {
    "app" -> "app::a" [label="owns", color="#000000"] [constraint=true]; // "owns" edge
    "app::a" -> "app::b" [label="uses", color="#7f7f7f", style="dashed"] [constraint=false]; // "uses" edge
    "app::b" -> "app::a" [label="uses", color="#7f7f7f", style="dashed"] [constraint=false]; // "uses" edge
}
`;

test("reads the uses edges only", () => {
  assert.deepEqual(parseUses(DOT), [
    ["app::a", "app::b"],
    ["app::b", "app::a"],
  ]);
});

test("finds two modules that import each other", () => {
  assert.deepEqual(findCycles(parseUses(DOT), "app"), [["app::a", "app::b"]]);
});

test("finds a cycle through a third module", () => {
  const edges = [
    ["app::a", "app::b"],
    ["app::b", "app::c"],
    ["app::c", "app::a"],
    ["app::c", "app::leaf"],
  ];
  assert.deepEqual(findCycles(edges, "app"), [["app::a", "app::b", "app::c"]]);
});

test("layers from the leaves to the root are no cycle", () => {
  const edges = [
    ["app::service", "app::rules"],
    ["app::service", "app::ports"],
    ["app::rules", "app::ports"],
  ];
  assert.deepEqual(findCycles(edges, "app"), []);
});

test("leaves out the crate root and a module's edge to itself", () => {
  // The root declares and re-exports every module: it would close a cycle
  // with any module that names a re-exported path.
  const edges = [
    ["app", "app::a"],
    ["app::a", "app"],
    ["app::a", "app::a"],
  ];
  assert.deepEqual(findCycles(edges, "app"), []);
});

test("an allowed cycle matches whatever the order of its modules", () => {
  const allowed = [{ modules: ["app::db::history", "app::db"], reason: "impl Database split by domain" }];
  assert.equal(isAllowed(["app::db", "app::db::history"], allowed), true);
  assert.equal(isAllowed(["app::db", "app::db::other"], allowed), false);
  assert.equal(isAllowed(["app::db", "app::db::history", "app::x"], allowed), false);
});

test("an allowed cycle that no longer exists is reported", () => {
  const allowed = [
    { modules: ["app::db", "app::db::history"], reason: "found" },
    { modules: ["app::stt", "app::stt::transducer"], reason: "gone" },
  ];
  assert.deepEqual(unusedAllowed([["app::db", "app::db::history"]], allowed), [allowed[1]]);
  assert.deepEqual(unusedAllowed([], allowed), allowed);
});

test("checks the library and every binary, not tests or build scripts", () => {
  const packages = [
    {
      name: "jarvis-bench",
      targets: [
        { kind: ["lib"], name: "jarvis_bench" },
        { kind: ["bin"], name: "jarvis-bench" },
        { kind: ["test"], name: "echo" },
        { kind: ["custom-build"], name: "build-script-build" },
      ],
    },
    { name: "jarvis-shell", targets: [{ kind: ["staticlib", "cdylib", "rlib"], name: "jarvis_shell_lib" }] },
  ];
  assert.deepEqual(moduleTargets(packages), [
    { name: "jarvis-bench (lib)", pkg: "jarvis-bench", select: ["--lib"], root: "jarvis_bench" },
    { name: "jarvis-bench (bin jarvis-bench)", pkg: "jarvis-bench", select: ["--bin", "jarvis-bench"], root: "jarvis_bench" },
    { name: "jarvis-shell (lib)", pkg: "jarvis-shell", select: ["--lib"], root: "jarvis_shell_lib" },
  ]);
});

test("a graph with several modules and no uses edge is refused, never read as no cycle", () => {
  const empty = `
digraph {
    "app" [label="crate|app"];
    "app::a" [label="mod|a"];
    "app::b" [label="mod|b"];
}
`;
  assert.deepEqual(parseUses(empty), []);
  assert.match(graphGap(empty, "app"), /no "uses" edge/);
  assert.equal(graphGap(DOT, "app"), null);
});

test("text that is not a DOT digraph is refused", () => {
  assert.match(graphGap("", "app"), /digraph/);
  assert.match(graphGap("error: cargo modules failed\n", "app"), /digraph/);
});

test("only the pinned cargo-modules version is trusted", () => {
  assert.equal(versionGap("cargo-modules 0.28.0"), null);
  assert.match(versionGap("cargo-modules 0.29.0"), /0\.28\.0/);
  assert.match(versionGap(""), /0\.28\.0/);
});

/** The verdict of the check on one target whose call is `graphOf`, and its errors. */
async function verdict(graphOf) {
  const errors = [];
  const report = { log: () => {}, error: (line) => errors.push(line) };
  const failed = await checkCycles([{ name: "app (lib)", root: "app" }], graphOf, report);
  return { failed, errors: errors.join("\n") };
}

test("an empty graph fails the check", async () => {
  for (const stdout of ["", "digraph {\n}\n"]) {
    const { failed, errors } = await verdict(async () => ({ stdout, stderr: "" }));
    assert.equal(failed, true);
    assert.match(errors, /app \(lib\): cargo modules returned no/);
  }
});

test("a truncated graph fails the check", async () => {
  const stdout = `
digraph {
    "app" [label="crate|app"];
    "app::a" [label="mod|a"];
    "app::a" -> "app::b" [label="uses", color="#7f7f7f"];
`;
  const { failed, errors } = await verdict(async () => ({ stdout, stderr: "" }));
  assert.equal(failed, true);
  assert.match(errors, /app \(lib\): the DOT digraph is truncated/);
});

test("a cargo modules that fails fails the check", async () => {
  const { failed, errors } = await verdict(async () => {
    throw new Error("Command failed: cargo modules");
  });
  assert.equal(failed, true);
  assert.match(errors, /app \(lib\): Command failed/);
});
