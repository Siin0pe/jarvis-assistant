//! French words and phrases the claim rules read, lowercase with a straight
//! apostrophe.

/// Optional adverbs placed between the auxiliary and the past participle
/// (« J'ai donc annulé », « J'ai bien noté »).
pub(super) const AUXILIARY_ADVERBS: &[(&str, &str)] = &[
    ("j'ai donc ", "j'ai "),
    ("j'ai bien ", "j'ai "),
    ("j'ai déjà ", "j'ai "),
    ("j'ai deja ", "j'ai "),
    ("j'ai aussi ", "j'ai "),
    ("j'ai maintenant ", "j'ai "),
];

/// How an answer says it does, did or will do something, French (JAR-425).
pub(super) const ACTION_CLAIMS: &[&str] = &[
    // Present and future.
    "je vais ",
    "je m'arrête",
    "je m'arrete",
    "je me tais",
    // A pause said and not made: Jarvis goes on listening (JAR-485).
    "je me mets en pause",
    "je suis en pause",
    "je te laisse tranquille",
    "je ne réponds plus",
    "je ne t'écoute plus",
    "j'arrête d'écouter",
    "j'arrête de t'écouter",
    "j'arrête de répondre",
    "j'arrête de te répondre",
    "je coupe",
    "je retiens",
    "je retiendrai",
    "je prends note",
    "je prends bonne note",
    // « Je me souviendrai toujours de ce film » claims nothing.
    "je me souviendrai de",
    "je me souviendrai que",
    "je m'en souviendrai",
    "je note",
    "je le note",
    "je mets ",
    "je remplace",
    "je déplace",
    "je supprime",
    "je crée",
    "je regarde",
    "je cherche",
    "j'annule",
    "j'active",
    "je désactive",
    "je lance",
    "j'ouvre",
    "je ferme",
    "j'enregistre",
    "j'envoie",
    "je programme",
    // The music (JAR-553). Not « je passe à la suivante »: a quiz's question.
    "je remets la chanson",
    "je remets la musique",
    "je relance la musique",
    "je passe à la chanson",
    "je passe au morceau",
    // Past (JAR-425).
    "j'ai noté",
    "j'ai retenu",
    "j'ai activé",
    "j'ai désactivé",
    "j'ai coupé",
    "j'ai annulé",
    "j'ai supprimé",
    "j'ai créé",
    "j'ai déplacé",
    "j'ai modifié",
    "j'ai mis en pause",
    "j'ai mis à jour",
    "j'ai remplacé",
    "j'ai retiré",
    "j'ai ajouté",
    "j'ai effacé",
    "j'ai enregistré",
    "j'ai sauvegardé",
    "j'ai mémorisé",
    "j'ai programmé",
    "j'ai planifié",
    "j'ai envoyé",
    "j'ai écrit",
    "j'ai ouvert",
    "j'ai fermé",
    "j'ai lancé",
    "j'ai changé",
    "j'ai réglé",
    "j'ai fait le nécessaire",
    "j'ai terminé",
    "j'ai renommé",
    "j'ai reporté",
    "j'ai arrêté",
    "j'ai rajouté",
    "j'ai copié",
    "j'ai rangé",
    "j'ai corrigé",
    "j'ai rédigé",
    "j'ai installé",
    "j'ai téléchargé",
    "j'ai exporté",
    "j'ai partagé",
];

/// Claims that count only as a whole sentence (JAR-456).
pub(super) const WHOLE_SENTENCE_CLAIMS: &[&str] = &[
    "c'est noté",
    "c'est bien noté",
    "noté",
    "bien noté",
    "c'est fait",
    "c'est annulé",
    "c'est supprimé",
    "c'est créé",
    "c'est déplacé",
    "c'est modifié",
    "c'est enregistré",
    "c'est réglé",
    "c'est retenu",
    "c'est envoyé",
    "c'est ajouté",
    "c'est programmé",
    "c'est planifié",
    "c'est mis à jour",
    "c'est en pause",
    "c'est terminé",
    "terminé",
];

/// Words that may open a whole-sentence claim (« Voilà, c'est fait. »).
pub(super) const SENTENCE_LEADS: &[&str] = &[
    "voilà",
    "voila",
    "ok",
    "okay",
    "d'accord",
    "parfait",
    "très bien",
    "c'est bon",
];

/// The phrase that puts something, only before what it put.
pub(super) const PUT_PAST: &[&str] = &["j'ai mis "];

/// What « j'ai mis » puts when it claims an action.
pub(super) const PUT_DETERMINERS: &[&str] = &[
    "un ", "une ", "le ", "la ", "les ", "l'", "ton ", "ta ", "tes ", "votre ", "vos ", "ce ",
    "cet ", "cette ", "ces ",
];

/// « Je l'ai », « je les ai »: a claim only when the next word is the past
/// participle of an action (« Je l'ai annulé »).
pub(super) const PRONOUN_PAST: &[&str] = &[
    "je l'ai ",
    "je les ai ",
    "je t'ai ",
    "je te l'ai ",
    "je te les ai ",
    "je vous ai ",
    "je vous l'ai ",
    "je lui ai ",
    "je leur ai ",
];

/// Adverbs between « je l'ai » and its participle.
pub(super) const PRONOUN_ADVERBS: &[&str] =
    &["donc ", "bien ", "déjà ", "deja ", "aussi ", "maintenant "];

/// The participles, by their stem, that make « je l'ai » a claim.
pub(super) const ACTION_PARTICIPLES: &[&str] = &[
    "annulé",
    "supprimé",
    "créé",
    "déplacé",
    "modifié",
    "noté",
    "retenu",
    "mis ",
    "mise",
    "enregistré",
    "effacé",
    "ajouté",
    "retiré",
    "programmé",
    "planifié",
    "envoyé",
    "écrit",
    "ouvert",
    "fermé",
    "lancé",
    "changé",
    "réglé",
    "activé",
    "désactivé",
    "coupé",
    "remplacé",
    "sauvegardé",
    "mémorisé",
    "renommé",
    "arrêté",
    "reporté",
    "fait",
    "terminé",
    "rajouté",
    "copié",
    "rangé",
    "corrigé",
    "rédigé",
    "installé",
    "téléchargé",
    "exporté",
    "partagé",
];

/// What opens the subject of a passive claim.
pub(super) const THING_DETERMINERS: &[&str] = &["le ", "la ", "les ", "l'", "ton ", "ta ", "tes "];

/// The things Jarvis acts on, singular.
pub(super) const OWN_THINGS: &[&str] = &[
    "rappel",
    "minuteur",
    "volume",
    "son",
    "fichier",
    "dossier",
    "document",
    "fenêtre",
    "application",
    "écoute",
    "micro",
    "voix",
    "thème",
    "réglage",
    "paramètre",
    "préférence",
    "plugin",
    "extension",
    "événement",
    "modèle",
];

/// The auxiliaries of a passive claim, before its participle.
pub(super) const PASSIVE_AUXILIARIES: &[&str] = &[
    " a été ",
    " a bien été ",
    " ont été ",
    " ont bien été ",
    " est bien ",
    " sont bien ",
];

/// The English participles of a passive claim are in `en.rs`.
pub(super) const PASSIVE_PARTICIPLES: &[&str] = &[];

/// What « je vais » may introduce without acting, as whole words.
pub(super) const NO_ACTION_AFTER_FUTURE: &[&str] = &[
    "bien",
    "très bien",
    "plutôt bien",
    "mieux",
    "pas mal",
    "super",
    "bof",
    "à merveille",
    "te raconter",
    "t'expliquer",
    "te dire",
    "te répondre",
    "te donner",
    "te résumer",
    // « Je vais te la décrire : un chat dort. », of an attached image.
    "décrire",
    "te décrire",
    "te la décrire",
    "te le décrire",
    "te les décrire",
];

/// Words right before a claim that make it a condition or a reported
/// clause.
pub(super) const SUBORDINATORS: &[&str] = &["si", "que", "qu'"];

/// How an answer says it cannot, when a tool might do it (JAR-486).
pub(super) const REFUSAL_CLAIMS: &[&str] = &[
    "je ne peux pas",
    "je n'ai pas accès",
    "je ne vois pas d'écran",
    "je ne vois pas ton écran",
];

/// How an answer says what it is about to do.
pub(super) const ANNOUNCEMENTS: &[&str] = &[
    "je vais ",
    "j'essaie de ",
    "j'essaie d'",
    "laisse-moi ",
    "je regarde ",
];

/// Those that announce only where a clause opens.
pub(super) const AT_A_CLAUSE_START: &[&str] = &["laisse-moi ", "je regarde "];

/// Words that may open a clause before an announcement.
pub(super) const LINKS: &[&str] = &["alors", "donc", "et", "maintenant", "ok", "puis"];

/// Words that make an announcement tell when, not what comes next.
pub(super) const TIMES: &[&str] = &["quand", "lorsque"];

/// What « je vais » announces, after a tool ran, that asks for no other one.
pub(super) const NOTHING_TO_CALL: &[&str] = &[
    "attendre",
    "avoir besoin",
    "devoir",
    "essayer de te répondre",
    "essayer de t'expliquer",
    "essayer de t'aider",
    "essayer d'être",
    "être",
    "garder",
    "laisser",
    "m'arrêter là",
    "rester",
    "te laisser",
];

/// What makes an announcement wait for the user's answer.
pub(super) const WAITS_FOR_THE_USER: &[&str] =
    &["dis-moi", "dis moi", "si tu ", "quand tu ", "dès que tu "];

/// The start of a past of Jarvis's own, besides `PRONOUN_PAST`.
pub(super) const OWN_PAST: &[&str] = &["j'ai "];

/// What only a tool that changes something can have done, by the stem of its
/// participle.
pub(super) const CHANGED: &[&str] = &[
    "annulé",
    "supprimé",
    "effacé",
    "retiré",
    "créé",
    "ajouté",
    "déplacé",
    "renommé",
    "modifié",
    "remplacé",
    "reporté",
    "programmé",
    "planifié",
];

/// Who acts, before the verbs of `CHANGED` in the present or the future.
pub(super) const SUBJECT: &[&str] = &["je ", "j'"];

/// Whom it acts for, after `SUBJECT`.
pub(super) const RECIPIENTS: &[&str] = &["te ", "t'", "vous "];

/// What it acts on, named before.
pub(super) const OBJECTS: &[&str] = &["l'", "le ", "la ", "les "];

/// Words that make the present or the future wait for something, most often
/// for the user (« dis-moi lequel et je l'annule »).
pub(super) const WAITING: &[&str] = &[
    "dis-moi",
    "donne-moi",
    "si",
    "s'il",
    "quand",
    "lorsque",
    "dès que",
    "dès qu'",
    "une fois",
];

/// What joins it to something asked of the user (« précise lequel et je
/// l'annule »), unless the sentence opens with [`SUBJECT`].
pub(super) const AFTER_AN_ORDER: &str = " et ";

/// How an answer says it does not see something.
pub(super) const NOT_SEEN: &[&str] = &["je ne vois "];

/// The words that make it the screen.
pub(super) const ON_SCREEN: &[&str] = &["écran", "affiché"];

/// The words that name a mail in an answer.
pub(super) const MAIL_WORDS: &[&str] = &["mail", "e-mail", "email", "courriel", "brouillon"];

/// « Sent » with no object.
pub(super) const SENT_ALONE: &[&str] = &["c'est envoyé"];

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
    "corbeille",
];

/// Whether what follows « je vais bien » goes on with what it does: a French
/// infinitive (« bien noter », « mieux faire ») or « sûr » (« bien sûr,
/// j'annule »).
pub(super) fn acts_after(rest: &str) -> bool {
    let next: String = rest
        .trim_start()
        .chars()
        .take_while(|c| c.is_alphabetic())
        .collect();
    next == "sûr"
        || ["er", "ir", "re", "oir"]
            .iter()
            .any(|end| next.chars().count() > 3 && next.ends_with(end))
}

/// What follows [`NOT_SEEN`] at once when it is the file sent: « je ne vois pas de
/// chat sur l'image » describes the image.
pub(super) const NOT_ATTACHED: &[&str] = &[
    "pas d'image",
    "aucune image",
    "pas de photo",
    "aucune photo",
    "pas de pièce jointe",
    "aucune pièce jointe",
    "pas de fichier",
    "aucun fichier",
    "pas l'image",
    "pas la pièce jointe",
];

/// How an answer says it opened something.
pub(super) const OPENED: &[&str] = &["j'ai ouvert "];

/// The words before the file it opened.
pub(super) const FILE_DETERMINERS: &[&str] =
    &["le ", "la ", "l'", "les ", "ton ", "ta ", "tes ", "ce "];

/// The file, as an answer names it: the start of the word, plural or not.
pub(super) const FILE_NAMES: &[&str] = &[
    "document", "fichier", "image", "photo", "pièce", "pdf", "texte", "tableau", "cours",
];
