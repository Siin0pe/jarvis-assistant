# ADR-0065: A `.docx` that is not open is reached by a path the gate checks

- Status: Proposed
- Date: 2026-12-09
- Ticket: JAR-28

## Context

`jarvis.office` drives Word, PowerPoint and Excel through COM (JAR-26, JAR-27). Its tools name a
document by a window name or by a full path, and a path only selects a document that is already
open. JAR-28 adds the same Word tools on a file that is not open, as OOXML: the plugin opens the
file itself, on every system, with no Office.

The permission gate canonicalizes the arguments a manifest declares in `paths`, checks them against
Jarvis's data folder and the protected folders (ADR-0028, ADR-0054) and hands the canonical value to
the tool. `/document` cannot be declared: it may be a window name, which the gate would turn into a
path in the plugin's working folder. A first version of JAR-28 made `docx.read` and `docx.edit` open
any path they were given, so a read-only call with no card read any `.docx` in a folder the gate
refuses or asks about, and its text reached the model.

## Decision

- Two tools of their own open a file: `docx.read_file` (read-only, untrusted output) and
  `docx.edit_file` (asks on a card, `edit_document`). Their argument is `path`, declared as
  `paths = ["/path"]`, so the gate sees it before the plugin does.
- `docx.read` and `docx.edit` stay on the documents open in Word. They never open a file, and a
  path they are given only selects an open document.
- The file tools never fall back to COM, and the COM tools never fall back to a file: the model
  chooses, and each choice has its own permission.
- A change is a tracked change by `Jarvis`: `w:del` with `w:delText`, `w:ins`, `w:rPrChange`, with
  ids above every `w:id` of the part. Text already deleted is not read, and runs that hold anything
  but text (fields, drawings, breaks) are left as they are.
- Only `word/document.xml` is read and written. A text split by a bookmark or a proofing mark is
  not found as one text, and headers, footers, footnotes and comments are not reached.
- The write goes to a temporary file in the same folder, is synced, replaces the file by a rename,
  and the folder is synced. A crash leaves the old file or the new one, and may leave the temporary
  file behind. A read-only file is refused. The new file has the old file's permission bits, not its
  owner or its Windows ACL.
- A decompressed part is read up to 64 MiB, and refused past it: a small archive can inflate to
  gigabytes. The XML parser expands no entity.
- Only the deflate compression Office writes is built into `zip` (`zlib-rs`); AES, bzip2, LZMA,
  Zstandard and xz are not.

## Considered and rejected

- **`paths = ["/document"]` on the existing tools.** The gate refuses a path argument that is
  missing and replaces a name by a path, which breaks the COM route.
- **The plugin refusing the protected folders itself.** It does not know them (JAR-213).
- **One tool that opens the file when the document is not open.** The gate cannot know which of the
  two the call will be.

## Consequences

- A model that wants a closed file reads it with `docx.read_file`; in a protected folder it is
  asked, in Jarvis's data folder it is refused, as for every file tool.
- `office.list_open` lists only what is open: a file is named by the user or found by `jarvis.files`.
- Excel files are covered by [ADR-0119](ADR-0119-excel-files-by-path.md) and PowerPoint ones by
  [ADR-0120](ADR-0120-powerpoint-files-by-path.md).
