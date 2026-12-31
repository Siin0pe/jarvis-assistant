// The number of words each file held when check-word-lists.mjs came (JAR-805).
// A number only goes down, and an entry goes with its last word. A new entry or
// a higher number needs the maintainers' agreement (.github/AGENTS.md).

export const EXCEPTIONS = {
  "crates/jarvis-core/src/agent/given/people/en.rs": 4,
  "crates/jarvis-core/src/agent/given/people/fr.rs": 4,
  "crates/jarvis-core/src/agent/pending/en.rs": 1,
  "crates/jarvis-core/src/agent/pending/fr.rs": 4,
  "crates/jarvis-core/src/direct_command/en.rs": 4,
  "crates/jarvis-core/src/direct_command/fr.rs": 12,
  "crates/jarvis-core/src/listen/follow_up/lexicon/en.rs": 4,
  "crates/jarvis-core/src/listen/follow_up/lexicon/fr.rs": 14,
  "crates/jarvis-core/src/sentence/en.rs": 10,
  "crates/jarvis-core/src/sentence/fr.rs": 15,
  "crates/jarvis-protocol/src/spoken_name.rs": 18,
  "crates/jarvis-protocol/src/stop_words.rs": 1,
  "crates/jarvis-voice/src/answer/en.rs": 2,
  "crates/jarvis-voice/src/answer/fr.rs": 2,
  "crates/jarvis-voice/src/reading/en.rs": 124,
  "crates/jarvis-voice/src/reading/fr.rs": 199,
  "crates/jarvis-voice/src/reading/regnal.rs": 117,
  "crates/jarvis-voice/src/words/en.rs": 3,
  "crates/jarvis-voice/src/words/fr.rs": 3,
};
