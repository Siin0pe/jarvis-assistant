---
name: rust-book-review
description: Rust review checklist drawn from the official Rust Book (doc.rust-lang.org/book) - ownership and borrowing, String/&str, structs vs tuples, enums and impossible states, Result and ?, generics and traits, tests, closures and iterators, smart pointers, concurrency, async, patterns, graceful shutdown. Use it to review or check Rust code « by the Rust Book », on a diff or a whole codebase, and on your own diff before showing it.
---

# Rust review by the Rust Book

Source: https://doc.rust-lang.org/book/ — the pages read are listed at the end.
Each point names its page. What is a deduction, not a sentence of the book, is marked **[deduction]**: never present it as a rule of the book.

Method:
1. Run `cargo clippy --workspace --all-targets` first: many points below are already checked there.
2. Read the diff (or the code) point by point below.
3. When unsure of a wording, **read the book's page again** rather than quote from memory.
4. For each gap, name the page and propose the fix; a point already held by a lint or a project rule says so.

## Variables and control flow (ch03)
- Immutable by default; `mut` « conveys intent to future readers » (ch03-01).
- A condition is a `bool`, never an implicit conversion (ch03-05).
- To walk a collection, `for` rather than `while` over an index, which can panic and is slower (ch03-05).
- `loop` can return a value with `break value` (ch03-05).

## Ownership and borrowing (ch04)
- « functions do not take ownership of their arguments unless they need to » (ch04-03).
- A `&str` parameter rather than `&String` makes the API « more general and useful » (ch04-03). [deduction: the same for `&[T]` rather than `&Vec<T>`.]
- A `clone` is visible and may cost (ch04-01): every `clone` is justified; borrow when only a field is read.
- One mutable reference, or several immutable ones, never both (ch04-02).
- [deduction] A borrowed parameter cloned inside the function means the function should take the value: its caller moves it (`std::mem::take` on a field it is done with). `clippy::redundant_clone` does not see this case.

## Structs (ch05)
- Data that belong together and mean something: a struct with named fields, not a tuple — « in a struct you'll name each piece of data so it's clear what the values mean » (ch05-01, ch05-02). A tuple that holds an unnamed `bool` is a warning sign.

## Enums and states (ch06, ch18)
- A value that is « one of a possible set of values »: an enum, with its data in the variants (ch06-01).
- Several `bool`s that together describe one state: an enum of states, so impossible combinations cannot be written (ch18-03: « invalid states are now impossible because of the type system »).
- A call that must be followed by a check (« call `feed`, then look at `cut()` »): return the outcome in the return type (an enum), not in a state to read again.
- [deduction] Validate once by parsing into the type the deciding code keeps (« parse, don't validate »), and keep the flat text for the file and the wire; the parser has a borrowed check and a by-value conversion that moves the fields.
- `let … else` keeps the main path unindented; the `else` must diverge (ch06-03).
- `if let` loses the `match`'s exhaustiveness: keep it for when the other cases are truly ignored (ch06-03).

## Strings and collections (ch08)
- `String` owned, `&str` borrowed. No indexing `s[0]`: choose bytes or characters explicitly (ch08-02).
- `v.get(i)` returns `None` out of bounds; `v[i]` panics (ch08-01).
- Insert if absent: `entry(...).or_insert(...)` (ch08-03).

## Errors (ch09)
- An expected failure: `Result`, not `panic!` (ch09-03).
- In production code, `expect("reason")` rather than `unwrap()` (ch09-02) — and in this repository, neither outside tests (clippy `unwrap_used`, `expect_used`).
- `?` to propagate; it converts the error through `From`; do not mix `Result` and `Option` without `.ok()` / `.ok_or()` (ch09-02).
- Encode validity in a type (« Creating Custom Types for Validation ») so the checks are not repeated (ch09-03).

## Generics, traits, lifetimes (ch10)
- Generics cost nothing at run time (monomorphization) (ch10-01). Too many generic parameters: a sign to split (ch10-01).
- `impl Trait` as an argument; `where` for readability; `impl Trait` as a return for one concrete type (ch10-02).
- Never return a reference to a local value: return an owned value (ch10-03).

## Tests (ch11)
- Unit tests in the same file's `#[cfg(test)] mod tests`, which may test private items; integration tests in `tests/`, public API only (ch11-03).
- Code shared by integration tests: a subfolder (`tests/common/mod.rs`), not a file at the root of `tests/` (ch11-03).
- `assert_eq!` / `assert_ne!`, a message on `assert!`; `should_panic(expected = "...")` (ch11-01).
- [deduction] Descriptive test names: the book shows the example without making it a rule.

## Closures and iterators (ch13)
- Iterators are lazy: nothing happens without a consumer (`collect`, `sum`…) (ch13-02).
- `move` is mostly for handing a closure to a thread (ch13-01).
- [deduction] Prefer an iterator when it simplifies; keep a `for` when the loop carries a state or a non-trivial early exit.

## Smart pointers (ch15)
- `Box<T>`: heap, recursive types, trait objects, with no other overhead (ch15-01).
- `Rc<T>`: shared ownership, one thread (ch15-04).
- `RefCell<T>`: rules checked at run time, panics on a violation; compile-time checking stays « the best choice in the majority of cases »; never across threads (ch15-05).

## Concurrency (ch16)
- A value sent down a channel is moved; a channel closes when one side is dropped (ch16-02).
- `Mutex<T>`: the lock is released when the guard is dropped; it does not protect against deadlocks (ch16-03).
- `Rc` is not thread-safe: `Arc` across threads; for a plain counter, atomics (ch16-03).
- [deduction] Choose channels or `Arc<Mutex<T>>` by need; the book shows both without deciding.

## Async (ch17)
- Futures are lazy: nothing happens without `await` (ch17-01).
- A task yields only at an `await`: a long computation between two `await`s blocks the others (ch17-03).
- A `Stream` is the async iterator; `StreamExt` must be in scope (ch17-04).
- [deduction] Dropping a future cancels it: the book shows it with `select` and a timeout, without making it a general rule.

## Patterns (ch19)
- A `match` covers every case; an `if` guard turns the exhaustiveness check off (ch19-03).
- `_name` binds (and may move) the value, `_` binds nothing (ch19-03).
- `x @ pattern` tests and binds at once (ch19-03).

## Graceful shutdown (ch21)
- Close the sender before joining the workers, which see `Err` and leave their loop (ch21-03).
- `join` consumes the handle: `Vec::drain(..)` or `Option::take` (ch21-03).
- No `unwrap` in `drop`: a second panic aborts the program (ch21-03).

## Pages read
ch03-01, ch03-05, ch04-01, ch04-02, ch04-03, ch05-01, ch05-02, ch06-01, ch06-03, ch08-01, ch08-02, ch08-03, ch09-02, ch09-03, ch10-01, ch10-02, ch10-03, ch11-01, ch11-03, ch13-01, ch13-02, ch15-01, ch15-04, ch15-05, ch16-02, ch16-03, ch17-01, ch17-03, ch17-04, ch18-03, ch19-03, ch20-00 (introduction only), ch21-03.

Not read (read them before relying on them): ch09-00/01, ch11-02, ch13-03/04, ch15-02/03/06, ch16-01/04, ch17-00/02/05, the subpages of ch20 (unsafe, advanced traits and types, macros), ch21-01/02.
