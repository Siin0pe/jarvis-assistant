# ADR-0218: the model says the type of a cell's value and the kind of a change

- Status: Proposed
- Date: 2026-12-31
- Ticket: JAR-872
- Supersedes: in [ADR-0119](ADR-0119-excel-files-by-path.md), the rule that guessed from its characters whether a value is a number

## Context

`xlsx.write` took one string and the plugin decided from its characters: « 12 » became a number, « 12,5 » stayed text. The edit tools took an action beside optional fields, checked afterwards.

## Decision

1. **`xlsx.write` and `xlsx.write_file` take `content: {type: "number" | "text", value}`.** A number is digits, an optional `-`, and `.` or `,` before the decimals. A leading zero, or more than 15 digits, is refused with its reason.
2. **A formula keeps its own two tools**, so it is asked on a card each time: a manifest declares an effect per tool, not per argument.
3. **`docx` and `pptx` edits take `change: {kind, …}`**, parsed into one variant per kind: a missing field is refused by name.
4. **A replacement requires `which: "all" | "first"`.**

The closed lists sit inside an object of the schema, and `content` and `change` are refused unless they are objects: the card reads the value inside.

## Consequences

- « 12,5 » is written as a number; « 1,000 » said to be a number is one.
- The schema lists only `kind` or `type` and `value` as required: the plugin refuses the rest.
- In a closed file, « first » is the first occurrence the plugin can change: it passes over a text in a tracked insertion, an inline content control, a PowerPoint field, or a Word run holding a tab or a line break, as « all » does.
- Not measured: calls refused with a real model.

## Rejected

- **`formula` as a third type of `xlsx.write`**: the formula would lose its card on each write.
- **`oneOf` per kind**: not checked against the model server's grammar.
