//! French phrases, companions, hesitations and step verb forms of the direct
//! commands.

use super::command::DirectCommand;
use super::step::{Forms, StepVerb};

/// Each command's French phrases.
pub(super) const PHRASES: &[(DirectCommand, &[&str])] = &[
    (
        DirectCommand::CloseFollowUp,
        &["merci", "c'est bon", "c'est tout", "laisse tomber"],
    ),
    // The requests to stop listening or answering, said alone.
    (
        DirectCommand::Pause,
        &[
            "pause",
            // Sounds the same as « pause » in French. Added for that:
            // no transcript kept here shows the recognizer writing it.
            "pose",
            "arrête de m'écouter",
            "arrête de me répondre",
            "arrête de répondre",
            "ne me réponds plus",
            "ne réponds plus",
            "laisse-moi tranquille",
            "laisse-moi tranquille un moment",
            "laisse-moi tranquille s'il te plaît",
            "mets-toi en pause",
            "tais-toi un moment",
        ],
    ),
    (
        DirectCommand::EndSession,
        &["arrête d'écouter", "au revoir"],
    ),
    (DirectCommand::Repeat, &["répète"]),
    (DirectCommand::Shorter, &["plus court"]),
    // Not « d'accord » nor « ok »: with no card open they are for the model
    // or for someone else in the room (`over_a_card`).
    (
        DirectCommand::Yes,
        &[
            "oui",
            "ouais",
            "ouai",
            "ouaip",
            "ouii",
            "mais oui",
            "que oui",
            "vas-y",
            "vasy",
            "allez-y",
            "fais-le",
            "je confirme",
            "confirme",
        ],
    ),
    (DirectCommand::No, &["non", "nan"]),
    (
        DirectCommand::NewConversation,
        &["nouvelle conversation", "on recommence"],
    ),
    (
        DirectCommand::MuteVoice,
        &["réponds par écrit", "coupe ta voix", "tais-toi pour de bon"],
    ),
    (DirectCommand::UnmuteVoice, &["reparle", "remets ta voix"]),
    (DirectCommand::Relaunch, &["oui relance-le", "relance-le"]),
    (DirectCommand::Presence, &["es-tu là", "tu es là"]),
];

/// Sounds of someone who hesitates, in French.
pub(super) const HESITATIONS: &[&str] = &[
    "euh", "heu", "hum", "hmm", "hm", "mmh", "mh", "mm", "bah", "ben",
];

/// What a « oui » may be said with in French, and is none without it.
pub(super) const YES_COMPANIONS: &[&str] = &[
    "s'il te plaît",
    "s'il vous plaît",
    "merci",
    "bien sûr",
    "je te dis",
    "je t'ai dit",
    "j'ai dit",
    "je dis",
    "puisque je te dis",
    "puisque je te le dis",
    "je te le dis",
    "allez",
    "bon",
    "bien",
    "parfait",
    "exactement",
    "tout à fait",
    "absolument",
    "c'est ça",
    "c'est bon",
    "d'accord",
    "ok",
    "okay",
    "lance",
    "lance-le",
    "lance-la",
];

/// What a « non » may be said with in French: « non merci », « non, annule ».
pub(super) const NO_COMPANIONS: &[&str] = &["merci", "annule"];

/// What agrees to a card said by itself, in French.
pub(super) const AGREES: &[&str] = &["d'accord", "ok", "okay"];

/// What refuses a card whatever it asks, beside « non », in French.
pub(super) const REFUSES: &[&str] = &[
    "laisse",
    "laisse ça",
    "laisse-le",
    "laisse-la",
    "laisse-les",
    "laisse tomber",
    "oublie",
    "oublie ça",
    "surtout pas",
    "pas maintenant",
    "pas ça",
    "ne fais pas ça",
    "fais pas ça",
    "ne le fais pas",
];

/// What changes no refusal beside it, with what a « non » may be said with.
pub(super) const NEUTRAL: &[&str] = &[
    "mais",
    "en fait",
    "finalement",
    "attends",
    "bon",
    "ah",
    "oh",
    "s'il te plaît",
];

/// The French forms of `verb`.
pub(super) const fn forms(verb: StepVerb) -> Forms {
    let (imperatives, infinitives): (&[&str], &[&str]) = match verb {
        StepVerb::Delete => (&["supprime", "efface"], &["supprimer", "effacer"]),
        StepVerb::Cancel => (&["annule"], &["annuler"]),
        StepVerb::Remove => (&["retire", "enleve"], &["retirer", "enlever"]),
        StepVerb::Edit => (&["modifie"], &["modifier"]),
        StepVerb::Replace => (&["remplace"], &["remplacer"]),
        StepVerb::Write => (&["ecris"], &["ecrire"]),
        StepVerb::Send => (&["envoie"], &["envoyer"]),
        StepVerb::Change => (&["change"], &["changer"]),
        StepVerb::Enable => (&["active"], &["activer"]),
        StepVerb::Add => (&["ajoute"], &["ajouter"]),
        StepVerb::Create => (&["cree"], &["creer"]),
        StepVerb::Move => (&["deplace"], &["deplacer"]),
        StepVerb::Rename => (&["renomme"], &["renommer"]),
        StepVerb::Close => (&["ferme"], &["fermer"]),
        StepVerb::Open => (&["ouvre"], &["ouvrir"]),
        StepVerb::Link => (&["lie"], &["lier"]),
    };
    Forms {
        imperatives,
        infinitives,
    }
}

/// What may follow an imperative in French: « supprime-le ».
pub(super) const OBJECTS: &[&str] = &["ca", "le", "la", "les"];

/// How French says an infinitive back, enough to confirm; `{}` is the verb.
pub(super) const ALONE: &[&str] = &[
    "tu peux {}",
    "tu peux l'{}",
    "tu peux le {}",
    "tu peux la {}",
    "tu peux les {}",
];

/// How French refuses an imperative; `{}` is the verb.
pub(super) const NEGATED: &[&str] = &[
    "{} pas",
    "{} pas ca",
    "ne {} pas",
    "ne {} pas ca",
    "n'{} pas",
    "ne le {} pas",
    "ne la {} pas",
    "ne les {} pas",
    "ne l'{} pas",
];
