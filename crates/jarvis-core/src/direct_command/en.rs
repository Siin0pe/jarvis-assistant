//! English phrases, companions, hesitations and step verb forms of the direct
//! commands.

use super::command::DirectCommand;
use super::step::{Forms, StepVerb};

/// Each command's English phrases.
pub(super) const PHRASES: &[(DirectCommand, &[&str])] = &[
    (
        DirectCommand::CloseFollowUp,
        &["thanks", "thank you", "that's all", "never mind"],
    ),
    (
        DirectCommand::Pause,
        &[
            "stop listening to me",
            "stop answering",
            "stop answering me",
            "stop responding",
            "leave me alone",
            "leave me alone for a while",
        ],
    ),
    (DirectCommand::EndSession, &["stop listening", "goodbye"]),
    (DirectCommand::Repeat, &["repeat"]),
    (DirectCommand::Shorter, &["shorter"]),
    (
        DirectCommand::Yes,
        &[
            "yes",
            "yeah",
            "yep",
            "yup",
            "yea",
            "go ahead",
            "do it",
            "i confirm",
            "confirm",
        ],
    ),
    (DirectCommand::No, &["no", "nope", "nah"]),
    (
        DirectCommand::NewConversation,
        &["new conversation", "start over"],
    ),
    (DirectCommand::MuteVoice, &["text only", "mute your voice"]),
    (DirectCommand::UnmuteVoice, &["speak again", "voice on"]),
    (DirectCommand::Relaunch, &["yes restart it", "restart it"]),
    (DirectCommand::Presence, &["are you there"]),
];

/// Sounds of someone who hesitates, in English.
pub(super) const HESITATIONS: &[&str] = &["uh", "um"];

/// What a « yes » may be said with in English, and is none without it.
pub(super) const YES_COMPANIONS: &[&str] = &[
    "please",
    "thanks",
    "thank you",
    "i said",
    "of course",
    "sure",
    "all right",
    "alright",
];

/// What a « no » may be said with in English: « no thanks ».
pub(super) const NO_COMPANIONS: &[&str] = &["thanks", "thank you", "cancel"];

/// What agrees to a card said by itself, in English.
pub(super) const AGREES: &[&str] = &["all right", "alright"];

/// What refuses a card whatever it asks, beside « no », in English.
pub(super) const REFUSES: &[&str] = &[
    "never mind",
    "forget it",
    "leave it",
    "not now",
    "don't",
    "don't do it",
];

/// What changes no refusal beside it, with what a « no » may be said with.
pub(super) const NEUTRAL: &[&str] = &["but", "actually", "wait", "please"];

/// The English forms of `verb`.
pub(super) const fn forms(verb: StepVerb) -> Forms {
    let imperatives: &[&str] = match verb {
        StepVerb::Delete => &["delete"],
        StepVerb::Cancel => &["cancel"],
        StepVerb::Remove => &["remove"],
        StepVerb::Edit => &["edit"],
        StepVerb::Replace => &["replace"],
        StepVerb::Write => &["write"],
        StepVerb::Send => &["send"],
        StepVerb::Change => &["change"],
        StepVerb::Enable => &["enable"],
        StepVerb::Add => &["add"],
        StepVerb::Create => &["create"],
        StepVerb::Move => &["move"],
        StepVerb::Rename => &["rename"],
        StepVerb::Close => &["close"],
        StepVerb::Open => &["open"],
        StepVerb::Link => &["link"],
    };
    Forms {
        imperatives,
        infinitives: &[],
    }
}

/// What may follow an imperative in English: « delete it ».
pub(super) const OBJECTS: &[&str] = &["it", "them"];

/// English has no infinitive said back.
pub(super) const ALONE: &[&str] = &[];

/// How English refuses an imperative; `{}` is the verb.
pub(super) const NEGATED: &[&str] = &["don't {}", "don't {} it", "don't {} them"];
