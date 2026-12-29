//! English words the claim rules read, lowercase with a straight apostrophe.
//! A word ending with « - » is a stem: « delet- » reads « delete » and
//! « deleted ».

/// How Jarvis speaks of itself.
pub(super) const SUBJECTS: &[&str] = &["i", "i'", "let me"];

/// What a tool that only reads cannot have done.
pub(super) const CHANGES: &[&str] = &[
    "cancel-", "delet-", "remov-", "creat-", "add", "added", "adding", "mov-", "renam-", "modif-",
    "replac-", "postpon-", "schedul-", "set", "setting", "put",
];

/// What else Jarvis does with a tool.
pub(super) const DOES: &[&str] = &[
    "save", "saved", "updat-", "change", "changed", "changing", "turn-", "enabl-", "disabl-",
    "paus-", "stop", "stopped", "stopping", "start-", "skip-", "open", "opening", "close",
    "closed", "closing", "send", "sent", "sending", "done",
];

/// What a tool that only looks does, or the core when it opens a file.
pub(super) const LOOKS: &[&str] = &[
    "opened",
    "check",
    "checked",
    "checking",
    "looking",
    "searched",
    "searching",
];

/// What Jarvis keeps in mind: it may also only report what it read.
pub(super) const KEEPS: &[&str] = &["note", "noted", "remembered"];

/// What gives the user words: done once the words are there.
pub(super) const WRITES: &[&str] = &[
    "write",
    "written",
    "draft-",
    "correct-",
    "translat-",
    "rephras-",
];

/// How the user asks for words.
pub(super) const ASKS_FOR_WORDS: &[&str] = &["write", "draft", "correct", "translate", "rephrase"];

/// What asks to be told later: the words of such a request are not to write now.
pub(super) const REMINDS: &[&str] = &["remind-"];

/// What a request for words is about, or puts them in, besides [`THINGS`],
/// when it asks for a tool.
pub(super) const PLACES: &[&str] = &["note-", "desktop", "list", "time", "date", "appointment"];

/// The words that lead to a place.
pub(super) const INTO: &[&str] = &["in", "into", "on"];

/// What only Jarvis writes of when the user asks for words.
pub(super) const DRAFTS: &[&str] = &["draft"];

/// The words that may stand between the subject and its verb.
pub(super) const BETWEEN: &[&str] = &[
    "ll",
    "ve",
    "m",
    "will",
    "have",
    "going",
    "to",
    "try",
    "trying",
    "just",
    "quickly",
    "successfully",
    "already",
    "now",
    "also",
    "then",
];

/// Those of [`BETWEEN`] that make the verb a past.
pub(super) const PAST: &[&str] = &["ve", "have"];

/// Those of [`BETWEEN`] that a verb to come follows: any word then says a
/// step, listed or not.
pub(super) const TO_COME: &[&str] = &["ll", "will", "going to"];

/// What only tries: « let me think » is a step only after a reading, or with
/// a listed verb.
pub(super) const TRIES: &[&str] = &["let me"];

/// The words that follow them and ask for no tool: the answer itself does
/// them.
pub(super) const NO_STEP: &[&str] = &[
    "know", "be", "have", "keep", "leave", "let", "need", "wait", "stay", "not", "tell", "explain",
    "answer", "give", "show", "summari-", "describe", "say", "help", "miss", "my",
];

/// The end of an adverb that may stand there too.
pub(super) const ADVERB_END: &str = "ly";

/// What says an action without one of its verbs.
pub(super) const PHRASES: &[&str] = &["i'm leaving you alone"];

/// What claims only as a clause of its own that opens its sentence.
pub(super) const WHOLE: &[&str] = &[
    "noted",
    "it's done",
    "that's done",
    "all done",
    "i did it",
    "done",
    "all set",
];

/// « It's », before one of [`CHANGES`] alone.
pub(super) const IT_IS: &[&str] = &["it's"];

/// What claims nothing, though it reads as a claim.
pub(super) const NO_CLAIM: &[&str] = &["stop there", "stop here", "looking forward"];

/// The words a clause of Jarvis's may follow with no comma.
pub(super) const LEADS: &[&str] = &[
    "yes",
    "sure",
    "of course",
    "ok",
    "alright",
    "all right",
    "great",
    "and",
    "but",
    "now",
    "so",
    "then",
];

/// What makes the step after it wait for the user: « once you choose one, I'll
/// install it ». Not the step before it: « I'll remind you to call Paul when
/// you get home ».
pub(super) const WAITS: &[&str] = &[
    "send me",
    "once you",
    "when you",
    "once i have",
    "when i have",
];

/// What makes the step before it wait.
pub(super) const WAITS_AFTER: &[&str] = &[
    "when you like",
    "once you confirm",
    "once you tell me",
    "tell me which",
];

/// What also makes the step after it wait, but for « give me a second ».
pub(super) const GIVE_ME: &[&str] = &["give me"];

/// What makes a step wait before it or after it: « I'll cancel it if you like ».
pub(super) const IF_YOU: &[&str] = &["if you"];

/// What also makes the step after it wait, but only asks for an opinion after
/// one: « I'll set it for 7, let me know if you want another time ».
pub(super) const TELL_ME: &[&str] = &["tell me", "let me know"];

/// What makes « if you need anything else », after a step, a politeness.
pub(super) const NO_WAIT: &[&str] = &["anything else", "something else"];

/// What [`GIVE_ME`] asks for when it asks for nothing.
pub(super) const A_MOMENT: &[&str] = &["sec", "second-", "moment-", "minute-"];

/// « I noted that… » reports, after a reading.
pub(super) const THAT: &[&str] = &["that"];

/// What opens the subject of « the reminder has been deleted ».
pub(super) const DETERMINERS: &[&str] = &["the", "your"];

/// What else opens the place a request names (« in a file »).
pub(super) const ANY: &[&str] = &["a", "my", "this"];

/// The things Jarvis acts on, singular.
pub(super) const THINGS: &[&str] = &[
    "reminder",
    "timer",
    "sound",
    "file",
    "folder",
    "picture",
    "attachment",
    "window",
    "setting",
    "preference",
    "event",
    "voice",
    "theme",
];

/// The auxiliaries of such a sentence, before its participle.
pub(super) const PASSIVE: &[&str] = &["has been", "have been"];

/// What makes another its author.
pub(super) const BY: &[&str] = &["by"];

/// Words right before a refusal that make it a condition or a reported clause.
pub(super) const SUBORDINATORS: &[&str] = &["if", "whether"];

/// How an answer says it cannot, when a tool might do it.
pub(super) const REFUSALS: &[&str] = &["i can't", "i cannot"];

/// How an answer says it does not see something.
pub(super) const NOT_SEEN: &[&str] = &["i don't see", "i do not see"];

/// The words that make it the screen.
pub(super) const ON_SCREEN: &[&str] = &["screen", "select-"];

/// What follows [`NOT_SEEN`] at once when it is the file sent.
pub(super) const NOT_ATTACHED: &[&str] = &[
    "any image",
    "an image",
    "the image",
    "any attachment",
    "an attachment",
    "the attachment",
];

/// The words that name a mail in an answer.
pub(super) const MAILS: &[&str] = &["draft"];

/// How an answer says a mail was sent.
pub(super) const SENT: &[&str] = &["sent"];

/// « Sent » with no object.
pub(super) const SENT_ALONE: &[&str] = &["it's sent"];

/// How an answer says a mail, or its draft, was written.
pub(super) const WRITTEN: &[&str] = &["created", "drafted"];

/// The adverbs that may stand in such a sentence.
pub(super) const MAIL_ADVERBS: &[&str] = &["now", "successfully"];

/// Who a dictated message speaks to: English says it after the verb.
pub(super) const TO_YOU: &[&str] = &[];

/// The words before [`SENT`] and [`WRITTEN`] when the mail is their subject.
pub(super) const IS: &[&str] = &["been", "was", "is"];

/// What makes such a sentence a condition or a denial.
pub(super) const MAIL_NOT_CLAIMED: &[&str] =
    &["no", "not", "never", "when", "once", "after", "if", "trash"];
