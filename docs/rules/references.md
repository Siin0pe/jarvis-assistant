# Official references

The sources the code follows. When unsure how to write something, look it up there. Part of the rules of [AGENTS.md](../../AGENTS.md): every rule here was violated by generated code once, and a new one is added in the same change that fixes the mistake ([how](README.md#adding-a-rule)).
Code follows these sources. When unsure how to write something, look it up there, not in memory or in a blog.

| Topic | Reference |
|---|---|
| Idioms, errors, tests | [The Rust Book](https://doc.rust-lang.org/book/): [ch. 9, `Result` vs `panic!`](https://doc.rust-lang.org/book/ch09-03-to-panic-or-not-to-panic.html), [ch. 11, test organization](https://doc.rust-lang.org/book/ch11-03-test-organization.html) |
| Public API design | [Rust API Guidelines checklist](https://rust-lang.github.io/api-guidelines/checklist.html) |
| Standard library | [std docs](https://doc.rust-lang.org/std/) |
| Lints | [Clippy lint list](https://rust-lang.github.io/rust-clippy/stable/index.html) |
| Crates (serde, tokio, thiserror, ts-rs, rmcp…) | Their page on [docs.rs](https://docs.rs/) and their README, for the version in `Cargo.lock` |
| Tauri, Svelte, Vite | [v2.tauri.app](https://v2.tauri.app/), [svelte.dev/docs](https://svelte.dev/docs), [vite.dev](https://vite.dev/guide/) |

API Guidelines items this repository applies:

- **C-GOOD-ERR**: error messages are lowercase, without trailing punctuation (std convention).
- **C-FAILURE**: a public function returning `Result` has an `# Errors` section; one that can panic has a `# Panics` section (enforced by clippy).
- **C-COMMON-TRAITS** and **C-DEBUG**: public types derive `Debug`, `Clone`, `PartialEq`; fieldless enums also `Copy`, `Eq`, `Hash`.
- **C-SERDE**: data types derive `Serialize` / `Deserialize`.
- **C-CASE**, **C-GETTER**, **C-CONV**: RFC 430 casing; no `get_` prefix; `as_` / `to_` / `into_` conversions.
- **C-CUSTOM-TYPE**: an argument whose meaning is not obvious gets an enum or a struct, not a `bool` or an `Option`. A `bool` stays fine for an on/off setter whose name says it (`set_nodelay(bool)` in std).
- **C-CRATE-DOC** and **C-EXAMPLE**: a library crate's root doc has an example that compiles and runs as a doctest.
- Tests: unit tests in a `#[cfg(test)] mod tests` in the same file; contract tests across the public API in `tests/`.
