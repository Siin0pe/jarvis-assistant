//! The verbs of the steps a card asks about, as the user says them back
//! with their « oui »: « oui, supprime-le », « euh, oui, annule ». The
//! card compares the verb with its own steps (ADR-0157).

use std::sync::LazyLock;

/// What a step does, by the verb its card's question starts with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StepVerb {
    /// « supprime », « efface ».
    Delete,
    /// « annule ». Said without a « oui », it may as well refuse the card:
    /// it confirms only beside one, in all its forms.
    Cancel,
    /// « retire », « enlève ».
    Remove,
    /// « modifie ».
    Edit,
    /// « remplace ».
    Replace,
    /// « écris ».
    Write,
    /// « envoie ».
    Send,
    /// « change ».
    Change,
    /// « active ».
    Enable,
    /// « ajoute ».
    Add,
    /// « crée ».
    Create,
    /// « déplace ».
    Move,
    /// « renomme ».
    Rename,
    /// « ferme ».
    Close,
    /// « ouvre ».
    Open,
    /// « lie », of an account.
    Link,
}

/// A verb's forms, folded as `words` folds a transcript.
struct Forms {
    /// Said to Jarvis: « annule », « cancel ».
    imperatives: &'static [&'static str],
    /// In French, a question's first word; in English, the imperative is.
    infinitives: &'static [&'static str],
}

impl StepVerb {
    pub(super) const ALL: [Self; 16] = [
        Self::Delete,
        Self::Cancel,
        Self::Remove,
        Self::Edit,
        Self::Replace,
        Self::Write,
        Self::Send,
        Self::Change,
        Self::Enable,
        Self::Add,
        Self::Create,
        Self::Move,
        Self::Rename,
        Self::Close,
        Self::Open,
        Self::Link,
    ];

    const fn forms(self) -> Forms {
        let (imperatives, infinitives): (&[&str], &[&str]) = match self {
            Self::Delete => (&["supprime", "efface", "delete"], &["supprimer", "effacer"]),
            Self::Cancel => (&["annule", "cancel"], &["annuler"]),
            Self::Remove => (&["retire", "enleve", "remove"], &["retirer", "enlever"]),
            Self::Edit => (&["modifie", "edit"], &["modifier"]),
            Self::Replace => (&["remplace", "replace"], &["remplacer"]),
            Self::Write => (&["ecris", "write"], &["ecrire"]),
            Self::Send => (&["envoie", "send"], &["envoyer"]),
            Self::Change => (&["change"], &["changer"]),
            Self::Enable => (&["active", "enable"], &["activer"]),
            Self::Add => (&["ajoute", "add"], &["ajouter"]),
            Self::Create => (&["cree", "create"], &["creer"]),
            Self::Move => (&["deplace", "move"], &["deplacer"]),
            Self::Rename => (&["renomme", "rename"], &["renommer"]),
            Self::Close => (&["ferme", "close"], &["fermer"]),
            Self::Open => (&["ouvre", "open"], &["ouvrir"]),
            Self::Link => (&["lie", "link"], &["lier"]),
        };
        Forms {
            imperatives,
            infinitives,
        }
    }

    /// Whether a question that starts with `word`, folded, asks for this:
    /// « annuler » (un rappel), « cancel » (a reminder).
    pub(crate) fn starts(self, word: &str) -> bool {
        let forms = self.forms();
        forms.infinitives.contains(&word) || forms.imperatives.contains(&word)
    }
}

/// How a verb is said back to a card, each phrase as its folded words.
pub(super) struct Phrases {
    pub(super) verb: StepVerb,
    /// Enough to confirm: « tu peux l'envoyer ».
    pub(super) alone: Vec<Vec<String>>,
    /// Confirms beside a « oui », or by itself over a card that asks for just
    /// that ([`DirectCommand::over_a_card`](super::DirectCommand::over_a_card)):
    /// with no card open, « supprime-le » is a request.
    pub(super) beside: Vec<Vec<String>>,
}

/// The phrases of every verb, put together once.
pub(super) static PHRASES: LazyLock<Vec<Phrases>> =
    LazyLock::new(|| StepVerb::ALL.map(phrases).into());

fn phrases(verb: StepVerb) -> Phrases {
    let Forms {
        imperatives,
        infinitives,
    } = verb.forms();
    let split = |phrase: String| phrase.split(' ').map(str::to_owned).collect::<Vec<_>>();
    let mut alone = Vec::new();
    let mut beside = Vec::new();
    for imperative in imperatives {
        beside.push(split((*imperative).to_owned()));
        beside.push(split(format!("{imperative} ca")));
        for object in ["le", "la", "les", "it", "them"] {
            beside.push(split(format!("{imperative} {object}")));
        }
    }
    for infinitive in infinitives {
        for object in ["", "l'", "le ", "la ", "les "] {
            alone.push(split(format!("tu peux {object}{infinitive}")));
        }
    }
    if verb == StepVerb::Cancel {
        beside.append(&mut alone);
    }
    Phrases {
        verb,
        alone,
        beside,
    }
}

/// What refuses a step by its verb: « ne le supprime pas », « supprime
/// pas », "don't delete it".
pub(super) fn negated() -> impl Iterator<Item = Vec<String>> {
    StepVerb::ALL
        .into_iter()
        .flat_map(|verb| verb.forms().imperatives)
        .flat_map(|verb| {
            [
                format!("{verb} pas"),
                format!("{verb} pas ca"),
                format!("ne {verb} pas"),
                format!("ne {verb} pas ca"),
                format!("n'{verb} pas"),
                format!("ne le {verb} pas"),
                format!("ne la {verb} pas"),
                format!("ne les {verb} pas"),
                format!("ne l'{verb} pas"),
                format!("don't {verb}"),
                format!("don't {verb} it"),
                format!("don't {verb} them"),
            ]
        })
        .map(|phrase| phrase.split(' ').map(str::to_owned).collect())
}

/// Every way to say `verb` and nothing else: « annule », « annule-le ».
pub(super) fn said_alone(verb: StepVerb) -> Vec<Vec<String>> {
    let phrases = phrases(verb);
    phrases.alone.into_iter().chain(phrases.beside).collect()
}
