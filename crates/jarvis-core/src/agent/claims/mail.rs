//! An answer that says a mail was sent or written. The guard on claimed
//! actions stops at the first tool that changed something; a mail said sent
//! after a tool that sends none is still false, and the user counts on it
//! (JAR-489).

use super::own::after_each_lead;
use super::phrases::{
    BETWEEN, IS, MAIL_ADVERBS, MAIL_NOT_CLAIMED, MAILS, SENT, SENT_ALONE, SUBJECTS, TO_YOU, WRITTEN,
};
use super::words::{after, asks, holds, is_one, sentences, split};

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
    sentences(text)
        .iter()
        .filter(|sentence| !asks(sentence))
        .filter_map(|sentence| in_sentence(&split(sentence)))
        .max()
}

fn in_sentence(words: &[&str]) -> Option<MailClaim> {
    if words.iter().any(|word| is_one(word, &MAIL_NOT_CLAIMED)) {
        return None;
    }
    // « Le mail est bien parti », « c'est bien envoyé ».
    let words: Vec<&str> = words
        .iter()
        .copied()
        .filter(|word| !is_one(word, &MAIL_ADVERBS))
        .collect();
    if holds(&words, &SENT_ALONE) {
        return Some(MailClaim::Sent);
    }
    let named = words.iter().any(|word| is_one(word, &MAILS));
    [(&SENT, MailClaim::Sent), (&WRITTEN, MailClaim::Written)]
        .into_iter()
        .find_map(|(verbs, claim)| (named && done(&words, verbs)).then_some(claim))
}

/// Whether one of `verbs` is said in the first person, or of the mail (« le
/// mail est parti », « mail envoyé »): « Paul t'a envoyé un mail » is neither.
fn done(words: &[&str], verbs: &[&str]) -> bool {
    let own = (0..words.len()).any(|at| {
        after(&words[at..], &SUBJECTS).is_some_and(|rest| {
            rest.iter()
                .find(|word| is_one(word, &TO_YOU) || !is_one(word, &BETWEEN))
                .is_some_and(|verb| is_one(verb, verbs))
        })
    });
    // « Mail envoyé », not « tu as un brouillon enregistré ».
    let its = words
        .windows(2)
        .any(|pair| matches!(pair, [is, verb] if is_one(is, &IS) && is_one(verb, verbs)))
        || after_each_lead(words).any(
            |rest| matches!(rest, [mail, verb, ..] if is_one(mail, &MAILS) && is_one(verb, verbs)),
        );
    own || its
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
            "Parfait, mail envoyé !",
            "Ton mail est bien parti.",
            "C'est envoyé !",
            "C'est bien envoyé.",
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
            "Salut Paul, je t'ai envoyé un mail hier.",
            "Tu as bien envoyé le mail à Paul hier.",
            "Tu as un brouillon enregistré depuis lundi.",
            "Voici le mail : Bonjour Paul.",
            "Veux-tu que j'envoie le mail ?",
            "The email has not been sent.",
        ] {
            assert_eq!(claimed(text), None, "{text}");
        }
    }
}
