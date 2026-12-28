//! A step a card asks about, the verb that names it and the forms of that
//! verb in a language.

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
}

/// A verb's forms, folded as the direct commands fold a transcript.
pub(super) struct Forms {
    /// Said to Jarvis: « annule », « cancel ».
    pub(super) imperatives: &'static [&'static str],
    /// In French, a question's first word; in English, the imperative is.
    pub(super) infinitives: &'static [&'static str],
}

/// How a verb is said back to a card, each phrase as its folded words.
pub(super) struct Phrases {
    pub(super) verb: StepVerb,
    /// Enough to confirm: « tu peux l'envoyer ».
    pub(super) alone: Vec<Vec<String>>,
    /// Confirms beside a « oui », or by itself over a card that asks for just
    /// that (`DirectCommand::over_a_card`): with no card open, « supprime-le »
    /// is a request.
    pub(super) beside: Vec<Vec<String>>,
}
