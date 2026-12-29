# ADR-0175: Fluent catalogues and language tables for every text

- Status: Proposed
- Date: 2026-12-28
- Ticket: JAR-753
- Amends: [ADR-0082](ADR-0082-summaries-and-plugin-notices-in-each-language.md) and [ADR-0173](ADR-0173-plugin-messages-in-each-language.md)

## Context

Jarvis's texts were spread between the HUD's TypeScript modules, Rust
sentences and the `{ en, fr }` pairs of the protocol and plugin manifests.
Adding a language touched code at each surface, a plugin could only choose
between two texts, and a missing translation had no common check. The
design of 28 December 2026 chose Project Fluent catalogues per component with
English as the runtime fallback; this record fixes that mechanism, the
language table, its loaders, the plugin port and their checks.

## Decision

1. **One Fluent catalogue per language and per component**, at
   `texts/<lang>.ftl` in the component's folder: the HUD
   (`crates/jarvis-shell/src/lib/texts/`), the core (`crates/jarvis-core/texts/`),
   the shell (`crates/jarvis-shell/src-tauri/texts/`), the sign-in page
   (`crates/jarvis-plugins/texts/`) and each plugin
   (`plugins/<name>/texts/`). The language codes are `Lang::code` values
   (`fr`, `en`), the message ids are Fluent identifiers, and English is
   required. A missing message, a missing language or a translation whose
   Fluent formatting fails falls back to English at run time.
2. **`Lang` is the single declaration of the languages.** `Lang::ALL` lists
   them in the order the HUD offers them; a protocol test writes it to
   `crates/jarvis-shell/src/lib/protocol/fixtures/languages.json`, and the
   HUD's `LANGUAGES` (`src/lib/i18n.ts`) imports that file. No list of
   languages lives in the HUD code.
3. **`Localized` and `ToolLabel` are tables per language with English
   required.** They still serialize as an object keyed by language code, so
   manifests keep `{ en = "…", fr = "…" }` and the wire keeps
   `{ "en": "…", "fr": "…" }`. Deserialization refuses a missing `en` or an
   unknown language; the other languages are optional. `get(lang)` returns
   English when `lang` is absent. A manifest validation refuses any blank
   text; a plugin that translates only English is accepted and falls back to
   English. The core and plugins read `get(lang)` instead of fields named
   `en`/`fr`. `PROTOCOL_VERSION` is 80.
4. **`jarvis_protocol::i18n` fixes the Rust loader.** `Catalogue::parse`
   takes one language's Fluent source, bounded by `CATALOGUE_MAX_BYTES`
   (32 KiB, the revision sheet's bound), refuses parse errors and repeated
   ids, builds a concurrent `FluentBundle` with `use_isolating(false)` and
   reports `CatalogueError`. A message holding more than 128 `{` and `(` is
   refused before parsing: Fluent's parser recurses on each with no limit. A
   plugin catalogue holding more than 512 in all is refused too: formatting
   adds up the levels of the messages it follows.
   `Catalogues::parse` requires English;
   `Catalogues::format(lang, id, args)` formats in `lang`, falls back to
   English when the message is missing or cannot be formatted, and returns
   `MissingMessage`/`Format` when both fail. `MessageArgs` carries named texts,
   whole numbers and decimals. `Catalogues::plugin` reads a plugin's
   catalogues through `PluginCatalogues`, the port for its installed folder:
   it returns a bounded `CatalogueSource` per language or `None` when the
   plugin ships none, so a third-party plugin without the setting's language
   falls back to English. A catalogue is untrusted input: its size is bounded
   before parsing and Fluent is read with no user code.
5. **The HUD loads its catalogues through `src/lib/i18n.ts`.** Its catalogue
   is split by domain, `texts/<domain>/texts/<lang>.ftl`, so each file stays
   under `CATALOGUE_MAX_BYTES`; the loader puts a language's files in one
   bundle and refuses a message two of them declare. `texts.ts` keeps one
   member per text, a getter that reads the message in the language of the
   settings (`language.svelte.ts`), so a change redraws what shows it; dates
   and numbers take the locale the catalogue names (`locale`).
   `loadCatalogues(sources)` parses one Fluent source per language code,
   requires `en`, refuses a source over `CATALOGUE_MAX_BYTES` or a repeated
   message, and returns `Catalogues` with `format(language, key, args)`,
   `has(language, key)` and `languages`. `format` falls back to English when
   the language lacks the message or `formatPattern` reports an error.
   `@fluent/bundle` silently skips a malformed message when it parses a
   resource and reports duplicate ids from `addResource`, and `formatPattern`
   reports missing arguments through its `errors` array: the loader turns
   the first into a missing message (English serves it), the second into a
   load error, and the third into the English fallback.
6. **A CI check keeps the catalogues aligned.** `.github/scripts/check-i18n.mjs`
   reads the languages from the generated `Lang` fixture, finds every tracked
   `.ftl` under a `texts/` folder, requires every language of `Lang` in each
   component, and refuses a malformed catalogue, a repeated id, a message or
   attribute missing from a language, an extra message, or variables that
   differ from English's for the same message. It runs in the CI and in
   `local-ci.mjs`. It does not know the whole grammar: a test of
   `jarvis-protocol` parses every catalogue of the repository with
   `Catalogue::parse`, and another requires every language in every text of
   the repository's manifests.
7. **A plugin's `name` and `description` are localized for display** like its
   other messages; the model still reads the English text, and the signed list
   of plugins says it. A manifest may still write one string, read as English.
   This amends point 3 of
   [ADR-0173](ADR-0173-plugin-messages-in-each-language.md), and its points 4
   and 5: a plugin's Rust words and its window's words are its catalogues. The
   program builds them in; its window imports `texts.js`, which the shell
   writes from the installed plugin's bounded, checked catalogues, and reads it
   with the copy of Fluent the package carries. `PROTOCOL_VERSION` is 81.
8. **Language rules stay code**, one module per language: understanding and
   reading aloud are not catalogue entries. Adding a language adds a `Lang`
   variant, one catalogue per component and language, its rule modules and
   its voices; no logic changes. [The guide](../add-a-language.md) lists each
   entry.

## Consequences

- [ADR-0082](ADR-0082-summaries-and-plugin-notices-in-each-language.md)'s
  pairs become language tables with English required; its fallback to
  English and the check replace the rule that every manifest names French.
- Point 4 of [ADR-0173](ADR-0173-plugin-messages-in-each-language.md) no
  longer adds a field per language to `Localized` and `ToolLabel`; a new
  language adds a `Lang` variant and catalogues.
- The protocol's TypeScript bindings type `Localized` and `ToolLabel` as
  `{ en: string } & { [key in Lang]?: string }`; the HUD uses `get`/fallback
  where it read `fr` and `en` fields.
- `fluent-bundle` 0.16.0 (Apache-2.0 OR MIT, MSRV 1.67) and `@fluent/bundle`
  0.19.1 (Apache-2.0, Node >= 18) are the libraries. `cargo deny` accepts the
  Rust dependency licences (`self_cell`'s Apache-2.0 alternative among them)
  and no locked series is duplicated; `@fluent/bundle` carries no
  dependencies and matches the project's Node engines.
- A plugin window has no network: the shell serves it its plugin's catalogues
  and Fluent library from the installed folder. An application older than
  protocol 81 refuses a package whose manifest names a plugin with a table.
- The HUD's tutoiement guard reads its French catalogues, and
  `texts.test.ts` refuses a text written in a component or a module. The
  shell's catalogues hold the tray menu and its tooltip, the shell's notices
  and the start failure window; the tray and the shortcuts' notices follow a
  language change (JAR-754). The core's catalogues hold what it shows and says
  (JAR-755, `messages.rs`), and each plugin ships its own catalogues (JAR-756).

## Sources

- [ADR-0082](ADR-0082-summaries-and-plugin-notices-in-each-language.md),
  [ADR-0173](ADR-0173-plugin-messages-in-each-language.md),
  [ADR-0006](ADR-0006-typescript-bindings-ts-rs.md).
- `docs/architecture/core.md`, `docs/architecture/shell.md`,
  `docs/architecture/plugins.md`.
- Project Fluent: `fluent-bundle` 0.16.0 (`FluentResource::try_new`,
  `FluentBundle::add_resource`, `format_pattern`), `@fluent/bundle` 0.19.1
  (`FluentResource`, `FluentBundle.addResource`, `formatPattern`).
