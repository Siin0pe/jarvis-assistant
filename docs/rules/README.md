# Rules of the agent files

The rules every contributor and agent follows used to be one `AGENTS.md` of 449 lines (about 39,000 tokens, loaded in every session). They are now split by where they apply, so a session reads the short root and opens only the files of the zone and the themes it touches ([ADR-0075](../decisions/ADR-0075-agent-files-by-zone.md)).

| File | Holds |
|---|---|
| [AGENTS.md](../../AGENTS.md) | the root: checks that are never bypassed, commands, checklist, git workflow, and the index of the files below. Under 200 lines. |
| [code.md](code.md) | code rules, module layout and the design rules broken before |
| [concurrency.md](concurrency.md) | locks, queues, tasks, spans, cancellation |
| [tests.md](tests.md) | how a test proves something |
| [security.md](security.md) | checks that fail closed, paths, permissions, untrusted input |
| [data-and-config.md](data-and-config.md) | stored values, defaults, files the user edits |
| [build-and-docs.md](build-and-docs.md) | CI, lints, dependencies, documentation, git, proofs of a move |
| [numbers.md](numbers.md) | the numbers of the specification and the reference machine |
| [references.md](references.md) | official references |
| `crates/<crate>/AGENTS.md`, `plugins/AGENTS.md` | the rules of one zone, with a `CLAUDE.md` that imports them |

A rule is written once. `node .github/scripts/check-agent-docs.mjs` (in the local CI and the CI) fails when the root passes 200 lines, when a folder's `AGENTS.md` has no `CLAUDE.md` beside it, when a rule title appears twice, or when a link or a reference to a heading or a rule by its title points at nothing.

## Adding a rule

Add one line, in the same change that fixes the mistake, to the file where someone who is about to repeat it would be reading:

1. **One zone** (a crate or the plugins): that zone's `AGENTS.md`.
2. **Several zones, or no zone**: the theme file, chosen by what went wrong (a lock → `concurrency.md`; a test → `tests.md`; untrusted input → `security.md`; a stored value → `data-and-config.md`; CI, a lint, a dependency, a doc → `build-and-docs.md`; code layout → `code.md`; a value → `numbers.md`).
3. The line is `- **What to do**: what went wrong (JAR-N)`. Merge it into an existing rule when one covers it, keeping every case of both.
4. Search the files for the rule before you write it: `node .github/scripts/check-agent-docs.mjs` only catches an identical title.

## Where each rule went

The map below was produced by `node .github/scripts/check-agent-docs/compare-rules.mjs 278032f --table` on the pull request of JAR-309. It is a record, not kept up to date: the line numbers are those of `AGENTS.md` at commit `278032f`, and the same command with another ref checks that nothing of that ref is missing. Every line of the former file is found once; the ten lines edited on purpose are marked and are the only changes of wording (links changed target, the words did not).

| Line | Rule | Now at |
|---:|---|---|
| 3 | Instructions for AI coding agents working on this repository | AGENTS.md:3 |
| 5 | Jarvis is a local, voice-driven desktop assistant, multi-OS  | AGENTS.md:5 |
| 9 | 1. Read the Linear ticket (team JAR) and the project specifi | AGENTS.md:10 |
| 10 | 2. Read docs/decisions/ (the ADRs) and the section of docs/a | AGENTS.md:11 (edited: architecture.md is split into one file per part) |
| 11 | not | AGENTS.md:12 |
| 15 | Mandatory, for every contributor and every agent, with no exception. | AGENTS.md:16 |
| 17 | Never skip a check | AGENTS.md:18 |
| 18 | Never weaken a check without the human's explicit agreement in the conversation | AGENTS.md:19 |
| 19 | An exception says why, and goes when it no longer applies | AGENTS.md:20 |
| 20 | Report a check you could not run | AGENTS.md:21 |
| 24 | zero warnings | AGENTS.md:26 |
| 48 | Requirements and every other command: docs/setup.md. | AGENTS.md:50 |
| 52 | Go through it for the change and for the code it touches, be | AGENTS.md:55 (edited: the rules are no longer below) |
| 54 | Safe | AGENTS.md:57 |
| 55 | Concurrent | AGENTS.md:58 |
| 56 | Fast | AGENTS.md:59 |
| 57 | A library before code | AGENTS.md:60 |
| 58 | Ports and adapters | AGENTS.md:61 (edited: architecture.md is split) |
| 59 | DDD | AGENTS.md:62 |
| 60 | Numbers | AGENTS.md:63 (edited: the table moved) |
| 61 | Researched | AGENTS.md:64 |
| 62 | Proven | AGENTS.md:65 |
| 63 | Recorded | AGENTS.md:66 (edited: architecture.md is split; the rules are in several files) |
| 67 | Each rule below was violated by generated code once. Check y | AGENTS.md:97 (edited: the rules are in several files, and only those of the zone apply) |
| 69 | Add to this list yourself, without being asked. | AGENTS.md:99 (edited: there is no single list) |
| 71 | - fix a bug or a mistake, yours or someone else's; | AGENTS.md:101 |
| 72 | - are corrected by a review or by the human; | AGENTS.md:102 |
| 73 | - drop an approach that did not work; | AGENTS.md:103 |
| 74 | - hit behaviour that surprised you: a crate default, a lint  | AGENTS.md:104 |
| 76 | The line says what to do, then what went wrong. A longer bef | AGENTS.md:106 (edited: where a new rule goes, and the check that guards it) |
| 78 | The core holds no business features | docs/rules/code.md:42 |
| 79 | A plugin that acts between tool calls sends its notices from a task started in `on_initialized` | plugins/AGENTS.md:5 |
| 80 | Jarvis must run on the i5-3470, and is judged on larger machines | docs/rules/numbers.md:7 |
| 81 | Use the spec's numbers, never your own. | docs/rules/numbers.md:8 |
| 82 | "Always allow" covers one precise argument value | docs/rules/security.md:5 |
| 83 | Never edit an accepted ADR. | docs/rules/build-and-docs.md:5 |
| 84 | No fake data or invented API behaviour. | docs/rules/build-and-docs.md:6 |
| 85 | A write that must survive a crash | docs/rules/data-and-config.md:5 |
| 86 | Record one key of a file the user edits, never the whole parsed struct | docs/rules/data-and-config.md:6 |
| 87 | Search the ADRs for a value before changing it | docs/rules/build-and-docs.md:7 |
| 88 | A stored value Jarvis cannot read is an error, never a default. | docs/rules/data-and-config.md:7 |
| 89 | A default filled in for the user is not a choice | docs/rules/data-and-config.md:8 |
| 90 | A `ready` phase speaks only for the models the installer listed | crates/jarvis-models/AGENTS.md:5 |
| 91 | Re-read what a download changes when `models.state` changes | crates/jarvis-models/AGENTS.md:6 |
| 92 | A child module never holds the parent's service type | docs/rules/code.md:43 |
| 93 | A frame that offers navigation owes the way out of its last step | crates/jarvis-shell/AGENTS.md:15 |
| 94 | The HUD's second person is tutoiement, and a test guards it | crates/jarvis-shell/AGENTS.md:16 |
| 95 | When a test fails, find which side is wrong | docs/rules/tests.md:5 |
| 96 | A fact that changes is updated everywhere. | docs/rules/build-and-docs.md:8 |
| 97 | Check file length before you finish | docs/rules/build-and-docs.md:9 |
| 98 | Split a file that is at the limit before its next test has nowhere to go | docs/rules/build-and-docs.md:10 |
| 99 | Doc links survive a move | docs/rules/build-and-docs.md:11 |
| 100 | Give each doc comment to the item it describes, and read it again after a split | docs/rules/build-and-docs.md:12 |
| 101 | Run clippy, not only `rustc`, on code for another system | docs/rules/build-and-docs.md:13 |
| 102 | Clippy differs between versions | docs/rules/build-and-docs.md:14 |
| 103 | A port takes the contract's types, never an implementation's | docs/rules/code.md:44 |
| 104 | Never copy a value that grows at each step | docs/rules/code.md:45 |
| 105 | Never hold a lock across a wait that someone may need to cancel | docs/rules/concurrency.md:5 |
| 106 | A test fake keeps the trait's contract, cancel safety included | docs/rules/tests.md:6 |
| 107 | Check a request before any side effect it causes | docs/rules/security.md:6 |
| 108 | A sum of durations is made safe where it is validated | docs/rules/security.md:7 |
| 109 | A cancelled task checks its token before every side effect it starts | docs/rules/concurrency.md:6 |
| 110 | A test that writes a fixture checks what it wrote, and a missing export folder is a failure | docs/rules/tests.md:7 |
| 111 | A test asserts a measure's value, not only its presence | docs/rules/tests.md:8 |
| 112 | Test the dispatch of a server, not only the function it calls | docs/rules/tests.md:9 |
| 113 | A task that owes an end event gets a guard on its `JoinHandle` | docs/rules/concurrency.md:7 |
| 114 | Wait for an effect before dropping its owner in a test | docs/rules/tests.md:10 |
| 115 | Never await a passing state on a `watch` channel | docs/rules/concurrency.md:8 |
| 116 | Set an environment variable for one test in a child process | docs/rules/tests.md:11 |
| 117 | Run `cmd /C` with one word per argument | docs/rules/tests.md:12 |
| 118 | Prove a process was killed by its timing, not its exit code | docs/rules/tests.md:13 |
| 119 | Count Windows processes with `sysinfo`, never a PowerShell per check | docs/rules/tests.md:14 |
| 120 | Parse a format or wrap an OS API with its reference crate, never by hand | docs/rules/build-and-docs.md:15 |
| 121 | A streaming XML parser checks tag names, not how deep the tree nests | docs/rules/security.md:8 |
| 122 | `#[serde(deny_unknown_fields)]` does not cover a unit variant of an internally tagged enum | docs/rules/security.md:9 |
| 123 | Cancel on drop with `CancellationToken::drop_guard()` | docs/rules/concurrency.md:9 |
| 124 | Declare no feature on a `[workspace.dependencies]` entry that crates narrow | docs/rules/build-and-docs.md:16 |
| 125 | Run blocking I/O off the async threads and outside any lock | docs/rules/concurrency.md:10 |
| 126 | Plain data shared between tasks goes behind `parking_lot::Mutex` or `RwLock` | docs/rules/concurrency.md:11 |
| 127 | Stop the work when nobody reads its result | docs/rules/concurrency.md:12 |
| 128 | A failure the caller is owed is returned, never only logged | docs/rules/code.md:46 |
| 129 | Read every field of a value when one of them changes what the user is told | docs/rules/code.md:64 |
| 130 | A CI cache key that changes leaves its old entry behind | docs/rules/build-and-docs.md:17 |
| 131 | A YAML parser drops comments | docs/rules/build-and-docs.md:18 |
| 132 | Dry-run a dependency bot's configuration on this repository before relying on it | docs/rules/build-and-docs.md:19 |
| 133 | Test a file rotation with a rotated file held open on Windows | docs/rules/tests.md:15 |
| 134 | Kill a Unix process group yourself on drop | crates/jarvis-process/AGENTS.md:5 |
| 135 | Read a child's output as bytes, until the pipe closes, with a bound on what is kept of a line | crates/jarvis-process/AGENTS.md:6 |
| 136 | Point an FTS5 index at a key `VACUUM` keeps, or copy the content, and delete from it by a key it indexes | crates/jarvis-storage/AGENTS.md:5 |
| 137 | Declare a workspace dependency only when a crate inherits it | docs/rules/build-and-docs.md:20 |
| 138 | A task spawned during a turn stays in the turn's span | docs/rules/concurrency.md:13 |
| 139 | Tauri's `run` never returns | crates/jarvis-shell/AGENTS.md:17 |
| 140 | A command from the HUD or the CLI carries only what the user can say themselves | docs/rules/security.md:10 |
| 141 | Kill a Unix process group once more right after its leader is reaped | crates/jarvis-process/AGENTS.md:7 |
| 142 | A span whose fields every line needs must survive the log filter | docs/rules/concurrency.md:14 |
| 143 | Page with a cursor on a unique key, in the listing order | crates/jarvis-storage/AGENTS.md:6 |
| 144 | Fold both sides of a SQLite text search in Rust | crates/jarvis-storage/AGENTS.md:7 |
| 145 | Keep untrusted output in its own field, never folded into a message that gets logged | docs/rules/security.md:11 |
| 146 | A test that captures logs with `set_default` keeps a second subscriber alive | docs/rules/tests.md:16 |
| 147 | A test value must differ from the machine running the test | docs/rules/tests.md:17 |
| 148 | Prove a test fix on the test itself | docs/rules/tests.md:18 |
| 149 | Give each git worktree its own `target` folder | docs/rules/build-and-docs.md:21 |
| 150 | Start the model health relay before a command can arrive | crates/jarvis-core/AGENTS.md:5 |
| 151 | Say a part is ready only once it does its job | docs/rules/code.md:47 |
| 152 | Judge « stop » by the sound it cuts, never by `turn.ended`, when the model answers at once | docs/rules/tests.md:27 |
| 153 | Check the license of what a crate's features pull in, not only the crate's | docs/rules/build-and-docs.md:22 |
| 154 | Check a crate's `license` field is a valid SPDX expression, not only an allowed license | docs/rules/build-and-docs.md:23 |
| 155 | Check a crate's sources and its build needs, not only its name | docs/rules/build-and-docs.md:24 |
| 156 | Ship a third-party binary with the license and notices of the archive it comes from | docs/rules/build-and-docs.md:25 |
| 157 | Build rubato's FFT resampler with `FixedSync::Both` | crates/jarvis-voice/AGENTS.md:5 |
| 158 | Compare a path with a protected folder by the Unicode canonical caseless match, and a deny rule case-insensitively in NFC | docs/rules/security.md:12 |
| 159 | Read a Windows system folder from the Known Folders API | docs/rules/code.md:48 |
| 160 | A security check fails closed on what it did not see, and checks a rule where it applies | docs/rules/security.md:13 |
| 161 | Keep a state a client re-reads where it is published, never in a task that follows the bus | docs/rules/code.md:60 |
| 162 | A setting or state a client reads at start comes in the first snapshot, never from a HUD default | docs/rules/code.md:61 |
| 163 | Bound every queue a client fills by not reading | docs/rules/concurrency.md:15 |
| 164 | A queue's « the gap will be noticed » needs a mark of its own when no earlier item was delivered | docs/rules/concurrency.md:16 |
| 165 | Bound every request sent to the model by the profile's context size | docs/rules/code.md:65 |
| 166 | Never make the model judge whether a step is safe, as a defense | docs/rules/security.md:14 |
| 167 | Make a start failure visible without a console, and refuse a `RUST_LOG` word that is not a level | crates/jarvis-shell/AGENTS.md:18 |
| 168 | Give a native library to its build script yourself in CI, checked by SHA-256 | docs/rules/build-and-docs.md:26 |
| 169 | Read a library's release notes before porting code written for an older major | docs/rules/code.md:58 |
| 170 | Check a signal processor's own delay before switching it in and out of a stream | crates/jarvis-voice/AGENTS.md:6 |
| 171 | Read sherpa-onnx's speech detector frame by frame, and drop its segments | crates/jarvis-voice/AGENTS.md:7 |
| 172 | Link native libraries built with Rust's C runtime | docs/rules/build-and-docs.md:27 |
| 173 | An instruction in the system prompt agrees with what the core does with the answer | crates/jarvis-core/AGENTS.md:6 |
| 174 | Count the words a lexicon voice skips before trusting its speed | crates/jarvis-voice/AGENTS.md:8 |
| 175 | Read the model's implementation in sherpa-onnx before measuring a voice through it | crates/jarvis-voice/AGENTS.md:9 |
| 176 | Measure a voice's intelligibility before trusting its speed | docs/rules/numbers.md:9 |
| 177 | A test that needs a child process alive until it says so waits on a marker file, never on a sleep | docs/rules/tests.md:19 |
| 178 | A test on real threads checks a cost with a lower bound, and a difference of two sleeps only by its order of size | docs/rules/tests.md:20 |
| 179 | Measure a speed-up at rest, under the bench lock, before keeping it | docs/rules/numbers.md:10 |
| 180 | Check a library's limits on the values you give it | docs/rules/code.md:49 |
| 181 | Check a global shortcut library's Linux backend before trusting its `Ok` | crates/jarvis-shell/AGENTS.md:19 |
| 182 | Call `tauri-plugin-global-shortcut` off the async threads, and read its errors as text only | crates/jarvis-shell/AGENTS.md:20 |
| 183 | On tokio's paused clock, never act at the very instant of a deadline under test | docs/rules/tests.md:21 |
| 184 | Fold a sum of `f64` that may be empty from `0.0` | docs/rules/code.md:57 |
| 185 | llama-server sends a speed of 0 for the first token | crates/jarvis-model/AGENTS.md:5 |
| 186 | A bench measure is an emission's time after the engine's call returns | crates/jarvis-bench/AGENTS.md:5 |
| 187 | Pad a scene's end before a streaming recognizer finishes it | crates/jarvis-bench/AGENTS.md:6 |
| 188 | Count the audio a recognizer decodes, not only the audio it is given | crates/jarvis-bench/AGENTS.md:7 |
| 189 | Run a bench from a copy of its binary outside the shared `target/` | crates/jarvis-bench/AGENTS.md:8 |
| 190 | A test of a privilege reads the capability, never the user id | docs/rules/tests.md:22 |
| 191 | Choose a threshold from a corpus that includes the hard cases, not from a value that worked elsewhere | docs/rules/tests.md:26 |
| 192 | Read a voice from `models.lock`, never name one in code | docs/rules/data-and-config.md:11 |
| 193 | Check a synthetic clip with a recognizer before generating thousands | crates/jarvis-voice/AGENTS.md:10 |
| 194 | Scale a user's setting where its values matter | docs/rules/code.md:59 |
| 195 | Judge a lone wake word by where and how long it is, never by a transcript | crates/jarvis-voice/AGENTS.md:11 |
| 196 | Install torch on Linux from the CPU index only, and dry-run first | docs/rules/build-and-docs.md:48 |
| 197 | Prove a GPU run is on the GPU, in every process | docs/rules/numbers.md:12 |
| 198 | A crate the application links brings its CI setup to the Tauri jobs | docs/rules/build-and-docs.md:28 |
| 199 | Zip the shorter side first when it decides how many items are used | docs/rules/code.md:50 |
| 200 | Load ONNX Runtime yourself before any `ort` call | crates/jarvis-voice/AGENTS.md:12 |
| 201 | Keep a margin around a word cut out by its loudness before a recognizer hears it | crates/jarvis-voice/AGENTS.md:13 |
| 202 | Measure a second model session's memory and cores before choosing it | crates/jarvis-voice/AGENTS.md:14 |
| 203 | Free a large resource away from the thread that must keep time | docs/rules/concurrency.md:17 |
| 204 | Hand a snapshot to a queue under the lock that changes the value | docs/rules/concurrency.md:18 |
| 205 | A background write that fails is kept for a retry, and a reader waits for the writes asked before it | docs/rules/concurrency.md:19 |
| 206 | Check a ticket's wording against the spec's text before building it | docs/rules/build-and-docs.md:29 |
| 207 | Speak what is not a turn's answer under an id of its own, and never cut a running turn to serve a direct command that does not ask for it | crates/jarvis-core/AGENTS.md:7 |
| 208 | Never wait for an end the voice may not report | crates/jarvis-core/AGENTS.md:8 |
| 209 | Hold a listening timer only by what addresses Jarvis | crates/jarvis-core/AGENTS.md:9 |
| 210 | Read a word rule on a transcript in the sentence of each occurrence it judges | crates/jarvis-core/AGENTS.md:10 |
| 211 | A barge-in comes from words that are not Jarvis's echo, never from speech detected alone | crates/jarvis-voice/AGENTS.md:15 |
| 212 | A stop cuts every turn still sounding, ended ones included | crates/jarvis-core/AGENTS.md:11 |
| 213 | What a protocol command's doc promises, the core does, with a test through the command | docs/rules/tests.md:28 |
| 214 | A filter of one requirement covers only what it names | docs/rules/code.md:63 |
| 215 | A privacy claim names every right that goes online, never `network` alone | docs/rules/security.md:15 |
| 216 | An exception list fails on an entry that no longer applies | docs/rules/build-and-docs.md:30 |
| 217 | A check that reads `git diff` never sees a new file | docs/rules/build-and-docs.md:31 |
| 218 | A graph check fails on a graph it could not read | docs/rules/build-and-docs.md:32 |
| 219 | CI runs only on pull requests to `main` | docs/rules/build-and-docs.md:33 |
| 220 | Read a check's whole output before concluding | docs/rules/build-and-docs.md:34 |
| 221 | Check a dev tool's Node `engines` against the project's before adding it, and keep test settings out of `vite.config.ts` | docs/rules/build-and-docs.md:35 |
| 222 | Capture a HUD state by its demo instant, never in real time, and name the files `node --test` runs | crates/jarvis-shell/AGENTS.md:21 |
| 223 | A demo that scrolls a section to a row must scroll again as the section's asynchronous rows arrive | crates/jarvis-shell/AGENTS.md:22 |
| 224 | Add an npm dependency to the HUD with npm 11 when npm 10 fails | docs/rules/build-and-docs.md:50 |
| 225 | Test a native `<dialog>` by the opening it asked for, not by `:modal` | crates/jarvis-shell/AGENTS.md:23 |
| 226 | Wait for a command's outcome, not its sending, before asserting what the HUD does after it | crates/jarvis-shell/AGENTS.md:24 |
| 227 | Never name a Svelte prop or local `state` | crates/jarvis-shell/AGENTS.md:25 |
| 228 | Read a prop a component copies into `$state` through `untrack`, and a prop whose first non-null value starts a load inside an `$effect`, never by an `if` at the top level | crates/jarvis-shell/AGENTS.md:26 |
| 229 | Never act on a radio group's `change` when an arrow key caused it | crates/jarvis-shell/AGENTS.md:27 |
| 230 | A screen that changes the settings reads them again after each change it made, until the HUD gets the core's events | crates/jarvis-shell/AGENTS.md:28 |
| 231 | Read a `<select>`'s value from its own `change` event when a handler acts on it | crates/jarvis-shell/AGENTS.md:29 |
| 232 | Dispatch a `change` a Svelte handler must see with `{ bubbles: true }` | crates/jarvis-shell/AGENTS.md:30 |
| 233 | A screen another ticket reuses becomes a component, never a copy | crates/jarvis-shell/AGENTS.md:31 |
| 234 | Draw a control that follows the core from a writable `$derived` of the core's value, never from a `$bindable` prop passed one way | crates/jarvis-shell/AGENTS.md:32 |
| 235 | Write a run of inline parts on one template line in Svelte | crates/jarvis-shell/AGENTS.md:33 |
| 236 | A bar glows only while the thing it measures moves, and a button promises only what its command does | crates/jarvis-shell/AGENTS.md:34 |
| 237 | Mark a pending action with `aria-disabled` and its label, never `aria-busy` on a button | crates/jarvis-shell/AGENTS.md:35 |
| 238 | A setting the core publishes only for the HUD is read by the HUD | crates/jarvis-shell/AGENTS.md:36 |
| 239 | Bound a popup's content by the screen, never by `height: 100%` inside the frame | crates/jarvis-shell/AGENTS.md:37 |
| 240 | Pin a visually hidden element to a corner, and keep the windows from scrolling as a document | crates/jarvis-shell/AGENTS.md:38 |
| 241 | Give each block of text a box of its own with a height of whole lines, and follow a growing text on a scroll up only | crates/jarvis-shell/AGENTS.md:39 |
| 242 | Style scroll bars with `::-webkit-scrollbar*` alone where WebView2 and WebKit run, and keep `scrollbar-width`/`scrollbar-color` behind `@supports not selector(::-webkit-scrollbar)` | crates/jarvis-shell/AGENTS.md:40 |
| 243 | Never clip a focusable control with `clip-path` | crates/jarvis-shell/AGENTS.md:41 |
| 244 | A call that tells another service across an `.await` stays right when it is dropped there | docs/rules/concurrency.md:20 |
| 245 | Keep a state that each window reports per window | crates/jarvis-shell/AGENTS.md:42 |
| 246 | Mount a HUD part in the window the app opens, and test it on the app's store | crates/jarvis-shell/AGENTS.md:43 |
| 247 | Measure an animation's CPU in Chromium without a GPU before keeping its technique | crates/jarvis-shell/AGENTS.md:44 |
| 248 | Derive a HUD state from the order the core really sends, not from each event alone | crates/jarvis-shell/AGENTS.md:45 |
| 249 | Read the core's event order in its code before deriving a HUD state, never from a fixture | crates/jarvis-shell/AGENTS.md:46 |
| 250 | Give a demo's dates a time zone, and show a date as the language writes it | crates/jarvis-shell/AGENTS.md:47 |
| 251 | When the HUD cannot tell what an event did, the field goes to the core, not a copy of its rule to the HUD | crates/jarvis-shell/AGENTS.md:48 |
| 252 | Keep a refused call in the turn, not only its result | crates/jarvis-core/AGENTS.md:12 |
| 253 | Check a HUD change in the real window, not only under `?demo=` | crates/jarvis-shell/AGENTS.md:49 |
| 254 | Never trust a Tauri window getter for a state the system may change | crates/jarvis-shell/AGENTS.md:50 |
| 255 | Publish every input the user must see acknowledged, not only the state it changes | docs/rules/code.md:62 |
| 256 | Create a window hidden and show it once its page has loaded | crates/jarvis-shell/AGENTS.md:51 |
| 257 | Ask the system, not the page, whether a window is seen, and unminimize before showing it | crates/jarvis-shell/AGENTS.md:52 |
| 258 | Tell a page its window is gone, and let one Jarvis find another | crates/jarvis-shell/AGENTS.md:53 |
| 259 | Build a tray icon so that a missing AppIndicator never stops Jarvis | crates/jarvis-shell/AGENTS.md:54 |
| 260 | End Jarvis from a page through Tauri's core `app.exit`, and draw the page's own context menu in HTML | crates/jarvis-shell/AGENTS.md:55 |
| 261 | Read a wrapper plugin's source for the defaults it does not expose | crates/jarvis-shell/AGENTS.md:56 |
| 262 | `#[expect]` on a test function is unfulfilled when `clippy.toml` already allows the lint in tests | docs/rules/build-and-docs.md:36 |
| 263 | Check what « always » adds for a new tool that has no reason to confirm | docs/rules/security.md:16 |
| 264 | A tool that writes several files takes one path argument and derives the others | docs/rules/security.md:17 |
| 265 | Validate a hand-written file where it is read, not only where the program writes it | docs/rules/data-and-config.md:9 |
| 266 | A check written twice disagrees | docs/rules/build-and-docs.md:37 |
| 267 | An argument the gate must check is a path and nothing else | docs/rules/security.md:18 |
| 268 | Release a lock before waiting for what it only had to start | docs/rules/concurrency.md:21 |
| 269 | Refuse a declaration nothing acts on | docs/rules/security.md:19 |
| 270 | Never make up a permissive default for something a security check knows nothing about | docs/rules/security.md:20 |
| 271 | A compile-time feature is not the machine's | docs/rules/numbers.md:11 |
| 272 | Protect a shortcut by the keys it is set to, not only those the system gave it | crates/jarvis-shell/AGENTS.md:57 |
| 273 | A setting that keeps the microphone open or takes away a way to stop is asked on a card, and bounded, when the model changes it | docs/rules/security.md:21 |
| 274 | Fill a `tokio::sync::OnceCell` holding an `Option` with `new_with(Some(None))` | docs/rules/concurrency.md:22 |
| 275 | Test an escaping function on what it must not match, with random values | docs/rules/tests.md:23 |
| 276 | A sentence Jarvis wrote himself never shares the Markdown state of the answer | crates/jarvis-voice/AGENTS.md:16 |
| 277 | Squash onto the commit the branch was built on, never onto a `main` that moved | docs/rules/build-and-docs.md:38 |
| 278 | Two green pull requests can break `main` once both are merged | docs/rules/build-and-docs.md:39 |
| 279 | Decide from the events of the block, never from a state read after the whole block was consumed | crates/jarvis-voice/AGENTS.md:17 |
| 280 | Apply what a settings change implies under the settings' lock | docs/rules/concurrency.md:23 |
| 281 | Serialize a timer's expiry with every rearm that can replace it, from the check to the effect | docs/rules/concurrency.md:24 |
| 282 | Record a state only once the call that makes it true succeeded, or ask again | docs/rules/code.md:51 |
| 283 | Check each update channel with its own updater, not one list of endpoints | crates/jarvis-shell/AGENTS.md:58 |
| 284 | A file another machine downloads must sit on a published Release | docs/rules/build-and-docs.md:49 |
| 285 | Give every event its plugin scope in the same change | plugins/AGENTS.md:6 |
| 286 | Never give two files of one folder names that differ only by case | docs/rules/data-and-config.md:10 |
| 287 | A check for the crate a module uses reads its imports, not the paths in a body | docs/rules/build-and-docs.md:40 |
| 288 | A crate the responsibility map owns anywhere needs its owner declared in every other crate that uses it | docs/rules/build-and-docs.md:41 |
| 289 | A child's `use super::…` forms no cycle when the parent never uses the child, so the cycle check cannot see it | docs/rules/code.md:52 |
| 290 | Give every integration test that needs a feature its `required-features`, and check the tests too | docs/rules/tests.md:24 |
| 291 | A crate named only through a re-export escapes the responsibility map | docs/rules/build-and-docs.md:42 |
| 292 | A crate's shared error type names no crate that reaches the outside | docs/rules/code.md:53 |
| 293 | A helper three modules share is a leaf of the crate, not a child of one of them | docs/rules/code.md:54 |
| 294 | A voice command that speaks under an id of its own still ends that speech | crates/jarvis-core/AGENTS.md:13 |
| 295 | A check the CI runs, the local CI runs too | docs/rules/build-and-docs.md:43 |
| 296 | Two test files that need the same fixture import it from a leaf module | docs/rules/tests.md:25 |
| 297 | A file a cache key hashes stays where the key reads it | docs/rules/build-and-docs.md:44 |
| 298 | A TypeScript view model is derived from the generated protocol type, never declared again beside it | crates/jarvis-shell/AGENTS.md:59 |
| 299 | One module names a key for every screen | crates/jarvis-shell/AGENTS.md:60 |
| 300 | Read a `cfg`'s whole predicate, never the token just after `cfg(` | docs/rules/build-and-docs.md:45 |
| 301 | A loop that runs once per delta scans the pending text without collecting it | docs/rules/code.md:55 |
| 302 | Measure a text without building it when only its length is needed | docs/rules/code.md:56 |
| 303 | A `collect` that starts every worker before joining any is not needless | docs/rules/concurrency.md:25 |
| 304 | Prove a move by its normalised lines, then look for what depended on the old place | docs/rules/build-and-docs.md:46 |
| 305 | Add a dependency between workspace crates only with its entry | docs/rules/build-and-docs.md:47 |
| 309 | \| What \| Value \| Source \| | docs/rules/numbers.md:16 |
| 310 | \|---\|---\|---\| | docs/rules/numbers.md:17 |
| 311 | \| First word heard \| < 1.5 s median, < 3 s 90th percentile;  | docs/rules/numbers.md:18 |
| 312 | \| Idle resources \| GPU < 2 %, CPU < 3 % \| ENF-02 \| | docs/rules/numbers.md:19 |
| 313 | \| Turn interruption (barge-in, "stop") \| < 200 ms \| §6.2 \| | docs/rules/numbers.md:20 |
| 314 | \| Speech stops after `tts.stop()` or barge-in \| < 100 ms \| § | docs/rules/numbers.md:21 |
| 315 | \| Silence after « Jarvis » alone, then back to rest \| 8 s (` | docs/rules/numbers.md:22 |
| 316 | \| Listening after Jarvis spoke, without the wake word \| 20 s | docs/rules/numbers.md:23 |
| 317 | proposed | docs/rules/numbers.md:24 |
| 318 | \| Conversation paused after silence \| 1 min (`autoPauseMs`)  | docs/rules/numbers.md:25 |
| 319 | \| Longest listening delay the model may ask for \| 80 s (`idl | docs/rules/numbers.md:26 |
| 320 | \| Agent loop \| 12 steps max, 30 s per tool, one retry on a m | docs/rules/numbers.md:27 |
| 321 | \| System prompt \| ≤ 2,000 tokens \| §6.2 \| | docs/rules/numbers.md:28 |
| 322 | \| Token count of the system prompt budget test \| 1 token per | docs/rules/numbers.md:29 |
| 323 | \| Context \| 32,768 tokens, history summarized past 24,000 \|  | docs/rules/numbers.md:30 |
| 324 | \| Model cold start \| < 60 s \| §6.3 \| | docs/rules/numbers.md:31 |
| 325 | \| Model server start \| `/health` every 500 ms while loading, | docs/rules/numbers.md:32 |
| 326 | \| Model server health \| `/health` every 10 s; 3 failed check | docs/rules/numbers.md:33 |
| 327 | \| Crashed plugin \| restarted 3 times, then disabled with a n | docs/rules/numbers.md:34 |
| 328 | proposed | docs/rules/numbers.md:35 |
| 329 | proposed | docs/rules/numbers.md:36 |
| 330 | proposed | docs/rules/numbers.md:37 |
| 331 | proposed | docs/rules/numbers.md:38 |
| 332 | proposed | docs/rules/numbers.md:39 |
| 333 | \| HUD animation \| ≤ 30 fps, frozen when hidden \| §6.5 \| | docs/rules/numbers.md:40 |
| 334 | \| Telemetry tick \| every 1 s, only while the HUD is visible  | docs/rules/numbers.md:41 |
| 335 | \| Indicators' curves (CPU, GPU, tokens per second) \| the tic | docs/rules/numbers.md:42 |
| 336 | proposed | docs/rules/numbers.md:43 |
| 337 | \| Log rotation \| 10 MB, JSON Lines, 5 files kept (the one be | docs/rules/numbers.md:44 |
| 338 | proposed | docs/rules/numbers.md:45 |
| 339 | \| Test time limit (nextest) \| 30 s per test, then killed; 15 | docs/rules/numbers.md:46 |
| 340 | \| Secret Service connection (Linux) \| 5 s, then an error \| d | docs/rules/numbers.md:47 |
| 341 | \| Events kept for a subscriber that falls behind \| 1,024, th | docs/rules/numbers.md:48 |
| 342 | \| A turn's engine events waiting for the orchestrator \| 32,  | docs/rules/numbers.md:49 |
| 343 | \| Shortcut presses waiting for the core \| 1,024, then a new  | docs/rules/numbers.md:50 |
| 344 | \| Wait announcement of a slow turn \| `turn.working` (silent) | docs/rules/numbers.md:51 |
| 345 | \| Model download \| 30 s to connect, 60 s without a byte rece | docs/rules/numbers.md:52 |
| 346 | proposed | docs/rules/numbers.md:53 |
| 347 | \| Speech detection \| Silero VAD v6.3; threshold 0.5, shortes | docs/rules/numbers.md:54 |
| 348 | \| Echo cancellation's tail after the last reference sample \| | docs/rules/numbers.md:55 |
| 349 | \| Audio kept before a detected start (`pre_speech`) \| 1.2 s  | docs/rules/numbers.md:56 |
| 350 | \| Speech engine \| Kyutai's Pocket TTS: `french` with the voi | docs/rules/numbers.md:57 |
| 351 | proposed | docs/rules/numbers.md:58 |
| 352 | \| Short answer recovered (« oui », « non », « stop » alone)  | docs/rules/numbers.md:59 |
| 353 | proposed | docs/rules/numbers.md:60 |
| 354 | \| Voice threads' priority \| Windows `THREAD_PRIORITY_ABOVE_N | docs/rules/numbers.md:61 |
| 355 | \| Wake word score threshold \| 0.5 \| proposed (JAR-90): openW | docs/rules/numbers.md:62 |
| 356 | \| Wake word target \| fewer than 1 false wake per hour and un | docs/rules/numbers.md:63 |
| 357 | \| Wake word recordings, a series take kept \| one speech segm | docs/rules/numbers.md:64 |
| 358 | \| Wake word real negatives held out \| by speaker: 5 % choose | docs/rules/numbers.md:65 |
| 359 | proposed | docs/rules/numbers.md:66 |
| 360 | \| Wake word false wakes allowed when training \| 0.2 per hour | docs/rules/numbers.md:67 |
| 361 | proposed | docs/rules/numbers.md:68 |
| 362 | proposed | docs/rules/numbers.md:69 |
| 363 | proposed | docs/rules/numbers.md:70 |
| 364 | proposed | docs/rules/numbers.md:71 |
| 365 | proposed | docs/rules/numbers.md:72 |
| 366 | proposed | docs/rules/numbers.md:73 |
| 367 | proposed | docs/rules/numbers.md:74 |
| 368 | proposed | docs/rules/numbers.md:75 |
| 369 | proposed | docs/rules/numbers.md:76 |
| 370 | proposed | docs/rules/numbers.md:77 |
| 374 | Vendored code stays as upstream wrote it | docs/rules/code.md:7 |
| 375 | Clippy enforces some rules of this file | docs/rules/code.md:8 |
| 377 | Commit the regenerated files | docs/rules/code.md:10 |
| 378 | - IDs are strings. No integer above 2^53 in anything seriali | docs/rules/code.md:11 |
| 379 | - Every serialized field of `jarvis-protocol` is `camelCase` | docs/rules/code.md:12 |
| 380 | - Input from the model and from the webview is untrusted: pa | docs/rules/code.md:13 |
| 381 | - Never render model or tool data with Svelte's `{@html}`. | docs/rules/code.md:14 |
| 382 | - OS-specific code sits behind a trait, in a `#[cfg(windows) | docs/rules/code.md:15 (edited: the rules are in several files) |
| 383 | - No `unwrap()` / `expect()` outside tests; every exception  | docs/rules/code.md:16 |
| 384 | - Errors: `thiserror` in libraries, `anyhow` in binaries; lo | docs/rules/code.md:17 |
| 385 | - Dependencies: stable releases only (ADR-0008). Tauri: the  | docs/rules/code.md:18 |
| 386 | - All repository content (code, comments, docs, commit messa | docs/rules/code.md:19 |
| 387 | - Logs and events of a turn carry its `turn_id` (ENF-10); ne | docs/rules/code.md:20 |
| 388 | - Every new behaviour and every bug fix gets a test that fai | docs/rules/code.md:21 |
| 389 | - Storage goes through `crates/jarvis-storage`: no SQL elsew | docs/rules/code.md:22 |
| 391 | Worked examples of each rule (errors, docs, ts-rs types, unt | docs/rules/code.md:24 |
| 395 | - Declare every app command in the app manifest of `src-taur | crates/jarvis-shell/AGENTS.md:7 |
| 396 | - Keep an explicit CSP in `tauri.conf.json`; never set `"csp | crates/jarvis-shell/AGENTS.md:8 |
| 397 | - The HUD only displays: state comes from core events, actio | crates/jarvis-shell/AGENTS.md:9 |
| 398 | - Svelte 5 runes (`$state`, `$derived`, `$effect`); TypeScri | crates/jarvis-shell/AGENTS.md:10 |
| 399 | - Accessibility (ENF-07): real `<button>` / `<a href>` / lab | crates/jarvis-shell/AGENTS.md:11 |
| 403 | Code follows these sources. When unsure how to write somethi | docs/rules/references.md:4 |
| 405 | \| Topic \| Reference \| | docs/rules/references.md:6 |
| 406 | \|---\|---\| | AGENTS.md:74 |
| 407 | \| Idioms, errors, tests \| The Rust Book: ch. 9, `Result` vs  | docs/rules/references.md:8 |
| 408 | \| Public API design \| Rust API Guidelines checklist \| | docs/rules/references.md:9 |
| 409 | \| Standard library \| std docs \| | docs/rules/references.md:10 |
| 410 | \| Lints \| Clippy lint list \| | docs/rules/references.md:11 |
| 411 | \| Crates (serde, tokio, thiserror, ts-rs, rmcp…) \| Their pag | docs/rules/references.md:12 |
| 412 | \| Tauri, Svelte, Vite \| v2.tauri.app, svelte.dev/docs, vite. | docs/rules/references.md:13 |
| 414 | API Guidelines items this repository applies: | docs/rules/references.md:15 |
| 416 | C-GOOD-ERR | docs/rules/references.md:17 |
| 417 | C-FAILURE | docs/rules/references.md:18 |
| 418 | C-COMMON-TRAITS | docs/rules/references.md:19 |
| 419 | C-SERDE | docs/rules/references.md:20 |
| 420 | C-CASE | docs/rules/references.md:21 |
| 421 | C-CUSTOM-TYPE | docs/rules/references.md:22 |
| 422 | C-CRATE-DOC | docs/rules/references.md:23 |
| 423 | - Tests: unit tests in a `#[cfg(test)] mod tests` in the sam | docs/rules/references.md:24 |
| 427 | - One module per domain, named after what it holds: a type g | docs/rules/code.md:28 |
| 428 | - Split a file when it mixes domains, or when it passes abou | docs/rules/code.md:29 |
| 429 | - File style `foo.rs` + `foo/bar.rs`, never `mod.rs`. Test h | docs/rules/code.md:30 |
| 430 | - A child module never imports its parent's items: state or  | docs/rules/code.md:31 |
| 431 | Split by dependency too, not only by domain | docs/rules/code.md:32 |
| 432 | Leaves first | docs/rules/code.md:33 |
| 433 | One direction | docs/rules/code.md:34 |
| 434 | Edges hold the outside | docs/rules/code.md:35 |
| 435 | - A use case never depends on an adapter crate: `jarvis-core | docs/rules/code.md:36 |
| 436 | - Re-export the public types at the crate root with `pub use | docs/rules/code.md:37 |
| 437 | - Split by domain or role, never by type: a file holds what  | docs/rules/code.md:38 |
| 441 | Trunk-based (ADR-0009): | AGENTS.md:110 |
| 443 | - Branch from up-to-date `main`: `feat/jar-N`, `fix/jar-N`,  | AGENTS.md:112 |
| 444 | - Pull request to `main`, squash merge. | AGENTS.md:113 |
| 445 | - One ticket, one pull request: follow-up work goes to the o | AGENTS.md:114 |
| 446 | - Commit and push only when the human asks for it. | AGENTS.md:115 |
| 447 | - Commits: short Conventional Commits, footer `Refs: JAR-N`  | AGENTS.md:116 |
| 448 | - In the PR, update the status of what you built in `docs/ar | AGENTS.md:117 (edited: architecture.md is split into one file per part) |
| 449 | - Never commit secrets (`.env`, keys, tokens). | AGENTS.md:118 |
