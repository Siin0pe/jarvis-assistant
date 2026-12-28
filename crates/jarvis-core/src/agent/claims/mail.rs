//! An answer that says a mail was sent or written. The guard on claimed
//! actions stops at the first tool of a turn, since « c'est noté » then
//! reports it; a mail said sent after a tool that sends none is still false,
//! and the user counts on it (JAR-489).

mod phrases;

use self::phrases::{MAIL_NOT_CLAIMED, MAIL_SENT, MAIL_WORDS, MAIL_WRITTEN, SENT_ALONE};
use super::words::{normalize, starts_a_word};

/// What an answer says of a mail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::agent) enum MailClaim {
    /// It was written, or its draft made.
    Written,
    /// It was sent.
    Sent,
}

/// What `text` says was done with a mail, « sent » before « written »; a
/// question, a condition and a denial say nothing.
pub(in crate::agent) fn claimed(text: &str) -> Option<MailClaim> {
    let text = normalize(text);
    let mut splitter = crate::SentenceSplitter::new();
    let mut sentences = splitter.feed(&text);
    sentences.extend(splitter.flush());
    sentences.iter().filter_map(|s| in_sentence(s)).max()
}

/// What `sentence`, normalized, says was done with a mail.
fn in_sentence(sentence: &str) -> Option<MailClaim> {
    let has = |phrases: &[&str]| phrases.iter().any(|phrase| whole(sentence, phrase));
    if sentence.contains('?') || has(MAIL_NOT_CLAIMED.as_slice()) {
        return None;
    }
    if has(SENT_ALONE.as_slice()) {
        return Some(MailClaim::Sent);
    }
    if !has(MAIL_WORDS.as_slice()) {
        return None;
    }
    if has(MAIL_SENT.as_slice()) {
        Some(MailClaim::Sent)
    } else {
        has(MAIL_WRITTEN.as_slice()).then_some(MailClaim::Written)
    }
}

/// Whether `phrase` is in `sentence` as whole words.
fn whole(sentence: &str, phrase: &str) -> bool {
    sentence.match_indices(phrase).any(|(at, _)| {
        starts_a_word(sentence, at)
            && !sentence[at + phrase.len()..]
                .chars()
                .next()
                .is_some_and(char::is_alphanumeric)
    })
}

#[cfg(test)]
mod tests {
    use super::{MailClaim, claimed};

    #[test]
    fn a_mail_said_sent_or_written_is_a_claim() {
        for text in [
            "Je viens d'ajouter l'interface. Le mail a été envoyé avec succès à ton adresse.",
            "J'ai bien envoyé le mail à Paul.",
            "Ton e-mail est parti !",
            "Mail envoyé.",
            "C'est envoyé !",
            "Le brouillon a été créé. Le mail a bien été envoyé.",
            "The email has been sent to Paul.",
            "I've sent your email.",
        ] {
            assert_eq!(claimed(text), Some(MailClaim::Sent), "{text}");
        }
        for text in [
            "Le mail a été créé pour toi. Il contient un objet.",
            "J'ai créé le brouillon.",
            "The draft has been created.",
        ] {
            assert_eq!(claimed(text), Some(MailClaim::Written), "{text}");
        }
    }

    #[test]
    fn a_question_a_condition_a_denial_and_another_object_claim_nothing() {
        for text in [
            "Le mail a été envoyé ?",
            "Le mail n'a pas été envoyé.",
            "Aucun mail n'a été envoyé.",
            "Une fois que le mail est envoyé, je te préviens.",
            "Quand le mail a été envoyé, tu reçois une copie.",
            "Je l'ai envoyé à la corbeille.",
            "Le mail est parti à la corbeille.",
            "Paul t'a envoyé un mail hier.",
            "Voici le mail : Bonjour Paul.",
            "Veux-tu que j'envoie le mail ?",
            "The email has not been sent.",
        ] {
            assert_eq!(claimed(text), None, "{text}");
        }
    }
}
