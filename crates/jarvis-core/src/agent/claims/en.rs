//! English words and phrases the claim rules read, lowercase with a straight
//! apostrophe.

/// Optional adverbs placed between the auxiliary and the past participle
/// (« I've already cancelled »).
pub(super) const AUXILIARY_ADVERBS: &[(&str, &str)] = &[
    ("i've just ", "i've "),
    ("i've already ", "i've "),
    ("i've now ", "i've "),
    ("i have just ", "i have "),
    ("i have already ", "i have "),
    ("i have now ", "i have "),
];

/// How an answer says it does, did or will do something, English (JAR-425).
pub(super) const ACTION_CLAIMS: &[&str] = &[
    // Present and future.
    "i will ",
    "i'll ",
    "i'm paused",
    "i'm pausing",
    "i'm leaving you alone",
    "i'm skipping to the next song",
    // Past (JAR-425).
    "i've done",
    "i've cancelled",
    "i've canceled",
    "i've deleted",
    "i've removed",
    "i've created",
    "i've moved",
    "i've modified",
    "i've updated",
    "i've changed",
    "i've saved",
    "i've noted",
    "i've remembered",
    "i've scheduled",
    "i've set ",
    "i've added",
    "i've opened",
    "i've closed",
    "i've sent",
    "i've stopped",
    "i've paused",
    "i've enabled",
    "i've disabled",
    "i've turned ",
    "i've put ",
    "i have done",
    "i have cancelled",
    "i have canceled",
    "i have deleted",
    "i have removed",
    "i have created",
    "i have moved",
    "i have modified",
    "i have updated",
    "i have changed",
    "i have saved",
    "i have noted",
    "i have remembered",
    "i have scheduled",
    "i have set ",
    "i have added",
    "i have opened",
    "i have closed",
    "i have sent",
    "i have stopped",
    "i have paused",
    "i have enabled",
    "i have disabled",
    "i have turned ",
    "i have put ",
    "i cancelled",
    "i canceled",
    "i deleted",
    "i removed",
    "i created",
    "i moved",
    "i modified",
    "i updated",
    "i changed",
    "i saved",
    "i noted",
    "i remembered",
    "i scheduled",
    "i set ",
    "i added",
    "i opened",
    "i closed",
    "i sent",
    "i stopped",
    "i paused",
    "i enabled",
    "i disabled",
    "i turned ",
];

/// Claims that count only as a whole sentence.
pub(super) const WHOLE_SENTENCE_CLAIMS: &[&str] = &[
    "noted",
    "it's done",
    "that's done",
    "all done",
    "i did it",
    "i've done it",
    "done",
    "all set",
];

/// Words that may open a whole-sentence claim (« OK, it's done. »).
pub(super) const SENTENCE_LEADS: &[&str] = &["ok", "okay", "alright", "all right", "great"];

/// English has no phrase that puts something.
pub(super) const PUT_PAST: &[&str] = &[];

/// English has no determiners after a putting phrase.
pub(super) const PUT_DETERMINERS: &[&str] = &[];

/// English has no pronoun past phrase.
pub(super) const PRONOUN_PAST: &[&str] = &[];

/// English has no adverb between a pronoun past and its participle.
pub(super) const PRONOUN_ADVERBS: &[&str] = &[];

/// English has no action participles in this phrase.
pub(super) const ACTION_PARTICIPLES: &[&str] = &[];

/// What opens the subject of a passive claim.
pub(super) const THING_DETERMINERS: &[&str] = &["the ", "your "];

/// The things Jarvis acts on, singular.
pub(super) const OWN_THINGS: &[&str] = &[
    "reminder",
    "timer",
    "sound",
    "file",
    "folder",
    "window",
    "setting",
    "preference",
    "event",
    "voice",
    "theme",
];

/// The auxiliaries of an English passive claim.
pub(super) const PASSIVE_AUXILIARIES: &[&str] = &[" has been ", " have been "];

/// The English participles of a passive claim.
pub(super) const PASSIVE_PARTICIPLES: &[&str] = &[
    "cancel",
    "deleted",
    "removed",
    "created",
    "moved",
    "updated",
    "changed",
    "saved",
    "scheduled",
    "set",
    "added",
    "opened",
    "closed",
    "stopped",
    "paused",
    "enabled",
    "disabled",
    "turned",
];

/// What « I will » may introduce without acting, as whole words.
pub(super) const NO_ACTION_AFTER_FUTURE: &[&str] = &[
    "be fine",
    "be okay",
    "tell you",
    "explain",
    "answer",
    "give you",
    "summarize",
    "summarise",
    "describe",
];

/// Words right before a claim that make it a condition or a reported
/// clause.
pub(super) const SUBORDINATORS: &[&str] = &["if", "whether"];

/// How an answer says it cannot, when a tool might do it.
pub(super) const REFUSAL_CLAIMS: &[&str] = &[
    "i can't",
    "i cannot",
    "i don't see a screen",
    "i don't see any screen",
    "i don't see your screen",
];

/// How an answer says what it is about to do.
pub(super) const ANNOUNCEMENTS: &[&str] = &["i will ", "i'll ", "i'm going to ", "let me "];

/// Those that announce only where a clause opens.
pub(super) const AT_A_CLAUSE_START: &[&str] = &["let me "];

/// Words that may open a clause before an announcement.
pub(super) const LINKS: &[&str] = &["and", "but", "now", "so", "then"];

/// Words that make an announcement tell when, not what comes next.
pub(super) const TIMES: &[&str] = &["when", "while"];

/// What « I will » announces, after a tool ran, that asks for no other one.
pub(super) const NOTHING_TO_CALL: &[&str] = &[
    "be",
    "have to",
    "keep",
    "leave",
    "let you",
    "need",
    "stop there",
    "try to be",
    "wait",
];

/// What makes an announcement wait for the user's answer.
pub(super) const WAITS_FOR_THE_USER: &[&str] = &[
    "tell me",
    "let me know",
    "if you ",
    "once you ",
    "when you ",
];

/// The start of a past of Jarvis's own.
pub(super) const OWN_PAST: &[&str] = &["i've ", "i have ", "i "];

/// What only a tool that changes something can have done, by the stem of its
/// participle.
pub(super) const CHANGED: &[&str] = &[
    "cancelled",
    "canceled",
    "deleted",
    "removed",
    "created",
    "added",
    "moved",
    "renamed",
    "modified",
    "replaced",
    "postponed",
    "scheduled",
];

/// How an answer says it does not see something.
pub(super) const NOT_SEEN: &[&str] = &["i don't see ", "i do not see "];

/// The words that make it the screen.
pub(super) const ON_SCREEN: &[&str] = &["screen"];

/// The words that name a mail in an answer.
pub(super) const MAIL_WORDS: &[&str] = &["mail", "e-mail", "email", "draft"];

/// « Sent » with no object.
pub(super) const SENT_ALONE: &[&str] = &["it's sent"];

/// How an answer says a mail was sent.
pub(super) const MAIL_SENT: &[&str] = &[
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
    "has been created",
    "was created",
    "i've created",
    "i created",
    "i've drafted",
];

/// What makes such a sentence a condition or a denial.
pub(super) const MAIL_NOT_CLAIMED: &[&str] =
    &["no", "not", "never", "when", "once", "after", "if", "trash"];

/// English has no infinitive ending read here.
pub(super) fn acts_after(_rest: &str) -> bool {
    false
}

/// What follows [`NOT_SEEN`] at once when it is the file sent: « je ne vois pas de
/// chat sur l'image » describes the image.
pub(super) const NOT_ATTACHED: &[&str] = &[
    "any image",
    "an image",
    "the image",
    "any attachment",
    "an attachment",
    "the attachment",
];

/// How an answer says it opened something.
pub(super) const OPENED: &[&str] = &["i've opened ", "i have opened ", "i opened "];

/// The words before the file it opened.
pub(super) const FILE_DETERMINERS: &[&str] = &["the ", "your "];

/// The file, as an answer names it: the start of the word, plural or not.
pub(super) const FILE_NAMES: &[&str] = &[
    "document",
    "file",
    "image",
    "photo",
    "picture",
    "attachment",
    "pdf",
    "text",
];
