# Add a language

A language is a `Lang` variant, one catalogue per component, its rule modules
and its voices ([ADR-0175](decisions/ADR-0175-i18n-catalogues-and-language-tables.md)).
No logic changes: each step adds an entry beside the French and English ones.
The steps below take `es` as the example.

`node .github/scripts/check-i18n.mjs` fails when a file that holds one of
these entries is missing from this guide, so the lists stay complete.

## 1. Declare the language

- Add the variant to `Lang` in `crates/jarvis-protocol/src/voice.rs`, in the
  order the HUD offers the languages, and its sentence to `voice_sample`.
- Run `cargo nextest run -p jarvis-protocol` and commit the bindings and
  `crates/jarvis-shell/src/lib/protocol/fixtures/languages.json` it writes.

## 2. Translate the catalogues

Add `es.ftl` beside each `en.ftl`, with the same messages and variables:

- the HUD: every `texts/` folder under `crates/jarvis-shell/src/lib/texts/`;
- the core: `crates/jarvis-core/texts/`;
- the shell: `crates/jarvis-shell/src-tauri/texts/`;
- the sign-in page: `crates/jarvis-plugins/texts/`;
- each plugin: the `texts/` folder under `plugins/`.

In every language's catalogues, also add what names the new language:

- `chrome-languages-es` and `first-launch-onboarding-parts-voice-es` in the HUD;
- an `[es]` arm to `value-language` in the core, and its choice to `LANGUAGE`
  in `crates/jarvis-core/src/settings_tool/table/values.rs`;
- in the new catalogues, `locale` and `window-locale` hold its `Intl` locale.

Register each new Rust catalogue in the `source` function the compiler then
asks for:

- `crates/jarvis-core/src/messages.rs`;
- `crates/jarvis-shell/src-tauri/src/i18n.rs`;
- `crates/jarvis-plugins/src/texts.rs`;
- `plugins/reminders/src/words.rs`;
- `plugins/weather/src/words.rs`;
- `plugins/websearch/src/words.rs`;
- `plugins/study/src/document/language.rs`.

Add `es = "…"` to every `{ en, fr }` table of each
`plugins/*/jarvis-plugin.toml`, names and descriptions included: the tests
refuse a shipped plugin that lacks one (only a third-party plugin falls back to
English). Add the language to `KnownSuggestion` in
`crates/jarvis-protocol/src/connection/known.rs` and to
`KnownServices::suggestion` beside it, its phrases and every localized entry
and tool text to the catalogue of `crates/jarvis-plugins/src/connection/known.rs`
and `crates/jarvis-plugins/src/connection/known/tools.rs`, and all of them to the test copy in
`crates/jarvis-protocol/src/mock/known.rs`. Add the installer's language to
`bundle.windows.nsis.languages` in `crates/jarvis-shell/src-tauri/tauri.conf.json`.

## 3. Write the rule modules

Understanding and reading aloud are code, one `es.rs` beside each `fr.rs`.

Where the turn's language picks the module, the compiler asks for the new arm:

- `crates/jarvis-core/src/agent/prompt.rs`
- `crates/jarvis-core/src/agent/prompt/numbers.rs`
- `crates/jarvis-core/src/orchestrator/continuation.rs`
- `crates/jarvis-core/src/settings_tool/wording.rs`
- `crates/jarvis-voice/src/answer.rs`
- `crates/jarvis-voice/src/reading.rs`
- `crates/jarvis-voice/src/stt/endpoint/unfinished.rs`
- `crates/jarvis-voice/src/words.rs`
- `crates/jarvis-voice/src/words/number.rs`
- `crates/jarvis-voice/src/tts/engine.rs`
- `crates/jarvis-voice/src/tts/engine/pocket.rs`
- `plugins/websearch/src/config.rs`
- `crates/jarvis-bench/src/metrics/normalize.rs`
- `crates/jarvis-bench/src/tts/kyutai.rs`
- `crates/jarvis-bench/src/tts/measure.rs`

Where every language is heard at once, **nothing asks**: add the module and
chain its list with the others, or Jarvis does not understand the language
there.

- `crates/jarvis-protocol/src/stop_words.rs`
- `crates/jarvis-core/src/sentence.rs`
- `crates/jarvis-core/src/direct_command.rs`
- `crates/jarvis-core/src/listen/follow_up/lexicon.rs`
- `crates/jarvis-core/src/agent/claims.rs`
- `crates/jarvis-core/src/agent/pending.rs`
- `crates/jarvis-core/src/agent/given/people.rs`
- `crates/jarvis-voice/src/wake/address/lexicon.rs`
- `plugins/reminders/src/given/change.rs`
- `plugins/reminders/src/given/delay.rs`
- `plugins/reminders/src/given/request.rs`
- `plugins/reminders/src/said/day.rs`
- `plugins/reminders/src/said.rs`
- `plugins/reminders/src/said_length.rs`
- `plugins/system/src/calculate/words.rs`
- `crates/jarvis-shell/src-tauri/src/system_paths/spelling.rs`

In `jarvis.reminders`, the lists of `said` and `said_length` are chained in one
place, the `heard!` macro of `plugins/reminders/src/heard.rs`: add `es` there,
and the compiler asks `es.rs` for every list.

## 4. Add a voice

- List a voice with `lang = "es"` in `models.lock`.
- Add the `voiceEs` setting to `crates/jarvis-core/src/settings_tool/table.rs`,
  with its `setting-voice-es` message in the core's catalogues, declared as
  `setting_voice_es` in `crates/jarvis-core/src/messages.rs`.
- Tell the model about it: name the new voice key in the description of
  `settings.set` in `crates/jarvis-core/src/settings_tool.rs`.
- Check that a recognition model of `models.lock` hears the language; the
  medium one hears only the languages its description names.

## 5. Check

`npm run ci` passes. A test that names the two languages takes the third one.
Then run the first launch, a spoken request and each screen in the new
language.
