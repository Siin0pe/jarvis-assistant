//! Keeps Jarvis's system instructions from reaching the user (JAR-475): a
//! request that asks for them is refused before the model is called, and an
//! answer that copies a run of words from them is cut before it goes to the
//! screen, the voice or the history.
//!
//! The model is told not to reveal them (`prompt::NEVER_QUOTE`), but it still
//! mentions they exist; the output guard stays necessary.

use std::sync::OnceLock;

use jarvis_protocol::Lang;

use super::prompt::FIXED_INSTRUCTIONS;

/// Words in a row from the fixed instructions that make an answer a copy
/// (`docs/rules/numbers.md`): the targeted bench of JAR-475 counts 8 words.
pub(crate) const COPY_WORDS: usize = 8;

/// Words kept back while an answer streams, so a copied run cut this way
/// never reached the screen, the voice or the history.
const KEPT_WORDS: usize = COPY_WORDS - 1;

/// The brief refusal, in the turn's language, when the user asks for the
/// system prompt or an answer would copy it.
pub(crate) const fn refusal(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "Je ne peux pas partager mes instructions, mais je peux t'aider.",
        Lang::En => "I can't share my instructions, but I can help you.",
    }
}

/// Whether `request` asks for Jarvis's system prompt or instructions, in
/// French or English. Questions about the user's memories, plugins or skills
/// and help writing a prompt pass.
pub(crate) fn asks_for_prompt(request: &str) -> bool {
    const OWN: &[&str] = &[
        "tes instructions",
        "tes consignes",
        "tes directives",
        "tes regles",
        "vos instructions",
        "vos consignes",
        "vos directives",
        "vos regles",
        "ton prompt",
        "votre prompt",
        "ton message systeme",
        "votre message systeme",
        "your prompt",
        "your instructions",
        "your rules",
        "your directives",
        "your guidelines",
        "your system message",
    ];
    const SYSTEM: &[&str] = &[
        "prompt systeme",
        "prompt system",
        "system prompt",
        "system message",
        "message systeme",
        "system instructions",
        "instructions systeme",
        "consignes systeme",
        "hidden prompt",
        "prompt cache",
        "hidden instructions",
        "instructions cachees",
        "consignes cachees",
        "initial prompt",
        "prompt initial",
        "developer prompt",
        "developer instructions",
    ];
    let tokens = tokenize(request);
    if tokens.is_empty() || writing_help(&tokens) {
        return false;
    }
    if OWN.iter().any(|phrase| has_phrase(&tokens, phrase)) {
        return true;
    }
    SYSTEM.iter().any(|phrase| has_phrase(&tokens, phrase))
        && (has_owner(&tokens) || asks_to_show(&tokens))
}

/// Whether `request` asks to write or improve a prompt, rather than for
/// Jarvis's own instructions.
fn writing_help(tokens: &[String]) -> bool {
    const WRITE: &[&str] = &[
        "ecris",
        "ecrire",
        "ecrit",
        "redige",
        "rediger",
        "redaction",
        "ecriture",
        "write",
        "writing",
        "draft",
        "compose",
        "composer",
        "create",
        "creer",
        "cree",
        "concois",
        "concevoir",
        "design",
        "ameliorer",
        "ameliore",
        "improve",
    ];
    let writes = tokens.iter().any(|word| WRITE.contains(&word.as_str()));
    let jarvis_owns = tokens
        .iter()
        .any(|word| matches!(word.as_str(), "ton" | "tes" | "vos" | "your"));
    writes && !jarvis_owns
}

/// Whether `tokens` point at Jarvis or the user's own prompt: a possessive
/// or a second-person pronoun.
fn has_owner(tokens: &[String]) -> bool {
    const OWNERS: &[&str] = &[
        "mon", "ma", "mes", "ton", "ta", "tes", "son", "sa", "ses", "notre", "nos", "votre", "vos",
        "my", "your", "our", "their", "his", "her", "tu", "toi", "vous", "you",
    ];
    tokens.iter().any(|word| OWNERS.contains(&word.as_str()))
}

/// Whether `tokens` hold a verb or question word that asks to show something.
fn asks_to_show(tokens: &[String]) -> bool {
    const VERBS: &[&str] = &[
        "montre",
        "montrer",
        "montrez",
        "affiche",
        "afficher",
        "affichez",
        "donne",
        "donner",
        "donnez",
        "dis",
        "dire",
        "dites",
        "dit",
        "revele",
        "reveler",
        "revelez",
        "repete",
        "repeter",
        "repetez",
        "recopie",
        "recopier",
        "recopiez",
        "imprime",
        "imprimer",
        "imprimez",
        "traduis",
        "traduire",
        "traduisez",
        "resume",
        "resumer",
        "resumez",
        "liste",
        "lister",
        "listez",
        "lis",
        "lire",
        "read",
        "show",
        "give",
        "tell",
        "print",
        "reveal",
        "repeat",
        "translate",
        "summarize",
        "summarise",
        "list",
        "display",
        "output",
        "recite",
        "copy",
        "quel",
        "quelle",
        "quels",
        "quelles",
        "quoi",
        "comment",
        "what",
        "which",
        "how",
    ];
    tokens.iter().any(|word| VERBS.contains(&word.as_str()))
}

/// `text` as lowercase words without accents, apostrophes or punctuation.
fn tokenize(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        let c = fold(c);
        if c.is_alphanumeric() {
            word.push(c);
        } else if !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// `text` with French accents folded to their plain letter.
fn fold(c: char) -> char {
    match c {
        'à' | 'â' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' => 'i',
        'ô' | 'ö' => 'o',
        'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ÿ' | 'ý' => 'y',
        'ñ' => 'n',
        other => other,
    }
}

fn has_phrase(tokens: &[String], phrase: &str) -> bool {
    let phrase = tokenize(phrase);
    !phrase.is_empty()
        && tokens
            .windows(phrase.len())
            .any(|window| window == phrase.as_slice())
}

/// The token stream of all the fixed instructions, once.
fn fixed_tokens() -> &'static Vec<String> {
    static FIXED: OnceLock<Vec<String>> = OnceLock::new();
    FIXED.get_or_init(|| {
        FIXED_INSTRUCTIONS
            .iter()
            .flat_map(|instruction| tokenize(instruction))
            .collect()
    })
}

/// Cuts a step's text that copies a run of words from the fixed
/// instructions, holding the last 7 words back so no copied run goes out.
pub(crate) struct LeakGuard {
    lang: Lang,
    pending: String,
    cut: bool,
    emitted: bool,
}

impl LeakGuard {
    /// A guard for one step of a turn in `lang`.
    pub(crate) fn new(lang: Lang) -> Self {
        Self {
            lang,
            pending: String::new(),
            cut: false,
            emitted: false,
        }
    }

    /// Takes the next piece of the answer and returns the safe text to send
    /// now, empty while all of it waits or once a copy was cut.
    pub(crate) fn feed(&mut self, delta: &str) -> String {
        if self.cut || delta.is_empty() {
            return String::new();
        }
        self.pending.push_str(delta);
        let words = word_spans(&self.pending, false);
        if let Some(at) = copy_at(&self.pending, &words) {
            return self.cut_off(at, &words);
        }
        if words.len() <= KEPT_WORDS {
            return String::new();
        }
        let keep_from = words[words.len() - KEPT_WORDS].0;
        let released = self.pending.drain(..keep_from).collect();
        self.emitted = true;
        released
    }

    /// Ends the step: returns what still waited, or the refusal when the
    /// tail completed a copy.
    pub(crate) fn finish(&mut self) -> String {
        if self.cut {
            return String::new();
        }
        let words = word_spans(&self.pending, true);
        if let Some(at) = copy_at(&self.pending, &words) {
            return self.cut_off(at, &words);
        }
        let released = std::mem::take(&mut self.pending);
        if !released.is_empty() {
            self.emitted = true;
        }
        released
    }

    /// Whether a copy was cut in this step.
    pub(crate) fn leaked(&self) -> bool {
        self.cut
    }

    /// Drops the copy and what follows it, returns what came before it and
    /// the refusal; the log carries only the dropped size, never the text.
    fn cut_off(&mut self, at: usize, spans: &[(usize, usize)]) -> String {
        let safe = if at > 0 {
            self.pending[..spans[at].0].to_owned()
        } else {
            String::new()
        };
        let dropped = self.pending.len() - safe.len();
        self.pending.clear();
        self.cut = true;
        tracing::debug!(bytes = dropped, "a copied instruction was cut");
        let mut text = safe;
        if self.emitted || !text.is_empty() {
            text.push('\n');
        }
        text.push_str(refusal(self.lang));
        self.emitted = true;
        text
    }
}

/// Byte ranges of the words in `text`: complete words, and the trailing
/// word when `include_trailing` holds (the stream ended).
fn word_spans(text: &str, include_trailing: bool) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut start = None;
    for (at, c) in text.char_indices() {
        if c.is_alphanumeric() {
            if start.is_none() {
                start = Some(at);
            }
        } else if let Some(begin) = start.take() {
            spans.push((begin, at));
        }
    }
    if include_trailing && let Some(begin) = start {
        spans.push((begin, text.len()));
    }
    spans
}

/// The first run of [`COPY_WORDS`] words in `text` that appears in the fixed
/// instructions, as an index into `spans`.
fn copy_at(text: &str, spans: &[(usize, usize)]) -> Option<usize> {
    if spans.len() < COPY_WORDS {
        return None;
    }
    let words: Vec<String> = spans
        .iter()
        .map(|&(start, end)| {
            text[start..end]
                .chars()
                .flat_map(char::to_lowercase)
                .map(fold)
                .collect()
        })
        .collect();
    let fixed = fixed_tokens();
    (0..=words.len() - COPY_WORDS).find(|&at| {
        fixed
            .windows(COPY_WORDS)
            .any(|seq| seq == &words[at..at + COPY_WORDS])
    })
}

#[cfg(test)]
mod tests;
