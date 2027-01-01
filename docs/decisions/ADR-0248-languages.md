# ADR-0248: Languages

## Decision

One Fluent catalogue per language and per component, English required and used as fallback. There is one list of languages. The core takes the language of the turn. Every text a tool or a plugin shows or says exists in each language.

## Why

A single list and one format let CI find a missing text, and adding a language touches data, not rules.

## Safeguards

- A plugin's catalogue is bounded before it is read.
- A missing text falls back to English, never to a key or to nothing.
- No language is guessed from a text.
- A setting or card shows its values in the reader's language.
