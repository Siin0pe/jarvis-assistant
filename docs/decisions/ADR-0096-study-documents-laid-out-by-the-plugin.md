# ADR-0096: The study plugin lays out its documents itself and prints them to PDF with the standard fonts

- Status: Proposed
- Date: 2026-12-13
- Ticket: JAR-402

## Context

A revision sheet and a set of exercises are documents the user prints or keeps: titles, a box of
what to remember, coloured code, definitions, pitfalls, a summary. A small local model writes
content well enough, but not a layout: given free text and a file type to choose, it leaves the
type out or writes a page of Markdown. The plugin needs a layout that does not depend on the
model, and a PDF by default, since that is what a student opens and prints.

Rendering HTML to PDF offline takes a browser engine or a layout engine. Every Rust crate that
converts HTML to PDF starts a headless Chrome or `wkhtmltopdf`, except `ironpress` (MIT), whose
1.7 release pins `lightningcss` at `1.0.0-alpha.71`: a pre-release, which ADR-0008 refuses.
Driving the user's Edge or Chrome would add a child process per document, a browser profile, and
a format that fails on a Linux machine without one.

## Decision

1. **The model fills a structure, never a layout.** `study.write_sheet` takes a title, the course,
   key points, sections (heading, text, points, definitions, code examples, pages), pitfalls and a
   summary; `study.write_exercises` takes exercises with a level (easy, medium, hard), a statement,
   code, an answer and pages. Each tool's description ends with an example of a full call, which a
   test parses and validates, so the example the model copies is always a valid call.
2. **One document model, four renderers** (`plugins/study/src/render/`): the plugin's HTML
   template in the HUD's light colours; the same design printed to A4 pages; a Word document
   through `jarvis-ooxml`; Markdown. `format` is `pdf` unless the user asks for `docx`, `md` or
   `html`, and the path must end with the format's extension.
3. **The PDF is written with `lopdf` and the standard fonts** (Helvetica, Helvetica-Bold, Courier,
   ISO 32000-1 §9.6.2.2) in `WinAnsiEncoding`: every reader has them, so the file embeds no font
   and needs no browser. The plugin breaks lines with Adobe's metrics of those fonts and shares the
   lines out over pages itself. A character outside `WinAnsiEncoding` is spelled in ASCII when a
   course uses it (`→` as `->`, `≤` as `<=`) and shown as `?` otherwise.
4. **A written document opens with the system's program** (the `open` crate, from
   `jarvis_study::opening` only), unless the model passes `open: false`.
5. **The exercises' correction is a second file of the same format**, `<name>-corrige.<extension>`,
   its path derived from the exercises', so the tool declares one path and the gate checks the
   folder of both files. The card names the exercises only, so the correction replaces no file:
   when its path is taken, the call is refused and writes nothing.

## Consequences

- The layout is the same whatever the model, and a test can check it part by part.
- A course in a script outside Latin-1 (Greek letters in a formula, Chinese) loses those
  characters in the PDF; the HTML, Word and Markdown files keep them. Embedding a font with a wider
  coverage is the way out if a user needs it.
- Code colouring is a small scanner per family of languages (C-like, scripts, SQL), not a parser:
  a token it misreads only takes the wrong colour.
