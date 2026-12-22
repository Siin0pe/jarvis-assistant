# ADR-0120: A PowerPoint file is changed one slide at a time, without a presentation library

- Status: Proposed
- Date: 2026-12-22
- Ticket: JAR-482
- Extends: [ADR-0065](ADR-0065-office-files-by-path.md), [ADR-0119](ADR-0119-excel-files-by-path.md)

## Context

Jarvis reached a PowerPoint presentation only when it was open in PowerPoint, on Windows. Word and
Excel files already have a second way, on the file itself, on every system and with no Office.

A slide's text is cut in runs, one per formatting, often in the middle of a word. A trial replaced
« Bilan » on the first slide of a deck where it stood in a title cut in three runs, across a link,
in a table, in a group and in a shape drawn twice (`mc:AlternateContent`), beside a chart, a field, a
transition and a timing. Release builds, 2026-12-22:

| Way | Shapes changed, of 5 | Parts rewritten | Other crates |
|---|---|---|---|
| `office_oxide` 0.1.17 (tried on a simpler deck) | misses a word cut in runs | 23, every slide and the notes | |
| `rpptx` 0.16.0, shape by shape | 4: not the one drawn twice | 1 | 133 in its tree, 41 names new to the workspace |
| `betteroffice-pptx` 0.7.1 | 5, not the second drawing | 1 | 121 in its tree |
| `jarvis-ooxml` | 5, both drawings | 1 | none |

`rpptx` and `betteroffice-pptx` do the work well. Both were first published in July 2026 and have
had 22 and 11 releases since; the second says its API may change between minor versions.

Read, not tried: `tinyoffice` 0.1.1 replaces in every slide and the notes, and was three weeks old;
`powerpoint-ooxml` 1.0.0 writes the file again from its own model of a slide; `ppt-rs` 0.2.39
replaces a slide's whole content; `ooxmlsdk` 0.16.0 gives typed parts, not text editing.

## Decision

- Two tools, as for Word and Excel: `pptx.read_file` (read-only, untrusted output) and
  `pptx.edit_file` (one slide, asks on a card, `edit_document`), with `paths = ["/path"]`. They take
  what `pptx.read` and `pptx.edit` take, and neither pair falls back to the other.
- **No presentation library for now.** The package and the XML tree are needed by the Word and Excel
  files anyway, so a library would replace the text editing of a slide alone (`pptx/text.rs`, about
  200 lines), for some forty more crates that are five months old.
- **`jarvis-ooxml` reads and writes**, and only the slide's part is written again. The slides' order
  and the links between parts are read there once, for this plugin, its Excel files and the study
  plugin.
- A replacement takes the formatting of the first letter it replaces. An inserted line takes the
  look of the shape's last paragraph.
- A shape's number counts every shape, a picture too, as PowerPoint numbers them.
- Refused: a presentation with a password to change it, and an insertion in a shape that has no text
  of its own, such as a table, a group or a picture.

## Consequences

- Linux has PowerPoint files; Windows has them without PowerPoint.
- The notes, the text of a chart and the text of a SmartArt are neither read nor changed. Text in
  a table or a group is read and replaced, not appended to.
- A presentation open in PowerPoint cannot be replaced on Windows, and the refusal says so.
- `.ppt` and `.odp` are not covered.
- `rpptx` and `betteroffice-pptx` are to be tried again before the editor grows (a slide added,
  removed or moved, a picture, a table): past the text, a library is the better choice.
