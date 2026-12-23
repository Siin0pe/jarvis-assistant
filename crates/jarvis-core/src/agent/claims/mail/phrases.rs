//! The phrases that claim a mail was sent or written, French then English,
//! lowercase with a straight apostrophe.

/// The words that name a mail in an answer (`mail.rs`).
pub(super) const MAIL_WORDS: &[&str] =
    &["mail", "e-mail", "email", "courriel", "brouillon", "draft"];

/// « Sent » with no object: only a mail is sent this way.
pub(super) const SENT_ALONE: &[&str] = &["c'est envoyé", "it's sent"];

/// How an answer says a mail was sent.
pub(super) const MAIL_SENT: &[&str] = &[
    "a été envoyé",
    "a bien été envoyé",
    "est envoyé",
    "est bien envoyé",
    "est parti",
    "est bien parti",
    "j'ai envoyé",
    "je l'ai envoyé",
    "je viens d'envoyer",
    "mail envoyé",
    "has been sent",
    "was sent",
    "is sent",
    "i sent",
    "i've sent",
    "i have sent",
    "email sent",
];

/// How an answer says a mail, or its draft, was written.
pub(super) const MAIL_WRITTEN: &[&str] = &[
    "a été créé",
    "a bien été créé",
    "est créé",
    "a été rédigé",
    "a été enregistré",
    "j'ai créé",
    "j'ai rédigé",
    "j'ai préparé",
    "je viens de créer",
    "has been created",
    "was created",
    "i've created",
    "i created",
    "i've drafted",
];

/// What makes such a sentence a condition or a denial.
pub(super) const MAIL_NOT_CLAIMED: &[&str] = &[
    "aucun",
    "pas",
    "jamais",
    "n'a",
    "n'est",
    "quand",
    "lorsque",
    "une fois",
    "dès",
    "après",
    "si",
    "no",
    "not",
    "never",
    "when",
    "once",
    "after",
    "if",
    "corbeille",
    "trash",
];
