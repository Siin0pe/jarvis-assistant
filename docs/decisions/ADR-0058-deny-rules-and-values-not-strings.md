# ADR-0058: A deny rule never lets an unreadable value through

- Status: Superseded by [ADR-0161](ADR-0161-permissions-on-whole-tools-only.md)
- Date: 2026-12-08
- Ticket: JAR-215, amended by JAR-241 before acceptance

## Context

A permission rule on an argument (a JSON pointer) compares a string with its glob (ADR-0024).
Any other value matched no rule, `deny` ones included: `to: ["a@x.fr"]` passed a rule that denies
`a@x.fr`, and the call followed the validation mode, so in `off` it ran. A tool whose argument is a
list (mail, invitations) would have made every `deny` on it useless.

## Decision

Fail closed.

- A `deny` rule reads a list element by element, and applies when any element matches its glob,
  compared as a single string is (case ignored, NFC).
- At the argument it names, a `deny` rule also applies to any value it cannot read: a number, a
  boolean, `null`, an object, or a list holding one of these or another list. The call is refused.
- On the way to the argument it names, a `deny` rule follows a list by index (`/to/0`), or by name
  through each of its elements (`/attendees/email`). It applies, and the call is refused, when it
  cannot follow the pointer: a string, a number, a boolean or `null` where an object is expected,
  or a list in a list (JAR-241).
- An `allow` rule matches a string only, never a list nor any other value: the call follows the
  validation mode. This is unchanged.

## Considered and rejected

- **Refuse every list at a denied argument.** A `deny` on one address would then forbid sending to
  any list of recipients.
- **Let an `allow` rule match a list whose elements all match.** It would approve with no card calls
  that are asked today; nothing needs it, and « always allow » only ever keeps a string.

## Consequences

- A tool that sends `null` for an optional argument a `deny` rule names is refused: it must leave the
  argument out.
- The same holds for an argument of mixed type: a `deny` on `settings.set`'s `/value` with `light`
  also refuses `false` there, whatever setting is changed. Over-refusing is the intended side.
- An argument the call leaves out matches no rule, at any depth, as before. So does an object that
  lacks the next name: `message` sent as `{}` says nothing of `/message/to`.
- A tool that sends `null` for an optional object on the way to a denied argument is refused: it
  must leave the object out.
- Where a list is followed by name, a token of digits is read as an index: a `deny` cannot name a
  field called `0` in every element of a list.
- The refusal reason stays « a permission rule refuses it »: no value is logged or quoted.
