//! The phrases a claim is read from, French then English, lowercase with a
//! straight apostrophe: a leaf the claim rules import.

/// Optional adverbs placed between the auxiliary and the past participle
/// (« J'ai donc annulé », « J'ai bien noté », « I've already cancelled »).
/// Stripping them keeps the verb table short while catching both forms.
pub(super) const AUXILIARY_ADVERBS: &[(&str, &str)] = &[
    ("j'ai donc ", "j'ai "),
    ("j'ai bien ", "j'ai "),
    ("j'ai déjà ", "j'ai "),
    ("j'ai deja ", "j'ai "),
    ("j'ai aussi ", "j'ai "),
    ("j'ai maintenant ", "j'ai "),
    ("i've just ", "i've "),
    ("i've already ", "i've "),
    ("i've now ", "i've "),
    ("i have just ", "i have "),
    ("i have already ", "i have "),
    ("i have now ", "i have "),
];

/// How an answer says it does, did or will do something, French then
/// English, lowercase with a straight apostrophe. Taken from the S1 bench
/// and beta 6 transcripts (JAR-425).
pub(super) const ACTION_CLAIMS: &[&str] = &[
    // Present and future, French.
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
    // Past, French (JAR-425).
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
    // Present and future, English.
    "i will ",
    "i'll ",
    "i'm paused",
    "i'm pausing",
    "i'm leaving you alone",
    // Past, English (JAR-425).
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

/// Claims that count only as a whole sentence: « C'est fait. » is one, « Ce
/// bouton, c'est fait pour changer de thème » is not (JAR-456).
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
    "noted",
    "it's done",
    "that's done",
    "all done",
    "i did it",
    "i've done it",
    "done",
    "all set",
];

/// Words that may open a whole-sentence claim (« Voilà, c'est fait. »,
/// « OK, it's done. »), followed by a comma or a space.
pub(super) const SENTENCE_LEADS: &[&str] = &[
    "voilà",
    "voila",
    "ok",
    "okay",
    "d'accord",
    "parfait",
    "très bien",
    "c'est bon",
    "alright",
    "all right",
    "great",
];

/// « J'ai mis », a claim only before what it put: an article or a
/// possessive (« J'ai mis la musique », « j'ai mis ton rappel »), never
/// « J'ai mis du temps à comprendre ».
pub(super) const PUT_PAST: &str = "j'ai mis ";

/// What « j'ai mis » puts when it claims an action.
pub(super) const PUT_DETERMINERS: &[&str] = &[
    "un ", "une ", "le ", "la ", "les ", "l'", "ton ", "ta ", "tes ", "votre ", "vos ", "ce ",
    "cet ", "cette ", "ces ",
];

/// « Je l'ai », « je les ai »: a claim only when the next word is the past
/// participle of an action (« Je l'ai annulé »), never « Je l'ai trouvé
/// drôle » (JAR-456).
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

/// The participles, by their stem, that make « je l'ai » a claim; a stem
/// matches its feminine and plural forms (« annulée », « supprimés »).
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

/// What opens the subject of a passive claim (`passive.rs`).
pub(super) const THING_DETERMINERS: &[&str] = &[
    "le ", "la ", "les ", "l'", "ton ", "ta ", "tes ", "the ", "your ",
];

/// The things Jarvis acts on, singular: only these make « … a été supprimé »
/// a claim.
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

/// The auxiliaries of a passive claim, before its participle. « Est bien
/// programmé » confirms what was just asked (JAR-523); « est programmé » alone
/// may tell what was there before, and « est maintenant fermé » a fact.
pub(super) const PASSIVE_AUXILIARIES: &[&str] = &[
    " a été ",
    " a bien été ",
    " ont été ",
    " ont bien été ",
    " est bien ",
    " sont bien ",
    " has been ",
    " have been ",
];

/// The English participles of a passive claim; the French ones are
/// [`ACTION_PARTICIPLES`].
pub(super) const PASSIVE_PARTICIPLES_EN: &[&str] = &[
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

/// What « je vais » or « I will » may introduce without acting, as whole
/// words: the answer itself (« Je vais te raconter une blague »), or how
/// Jarvis is (« Je vais bien, merci ! », the answer to « Comment tu vas ? »,
/// which the tools bench caught being asked again then replaced by « Je ne
/// l'ai pas encore fait. »).
pub(super) const NO_ACTION_AFTER_FUTURE: &[&str] = &[
    "bien",
    "très bien",
    "plutôt bien",
    "mieux",
    "pas mal",
    "super",
    "bof",
    "à merveille",
    "be fine",
    "be okay",
    "te raconter",
    "t'expliquer",
    "te dire",
    "te répondre",
    "te donner",
    "te résumer",
    "tell you",
    "explain",
    "answer",
    "give you",
    "summarize",
    "summarise",
];

/// How an answer says what it is about to do.
pub(super) const ANNOUNCEMENTS: &[&str] = &[
    "je vais ",
    "j'essaie de ",
    "j'essaie d'",
    "laisse-moi ",
    "je regarde ",
    "i will ",
    "i'll ",
    "i'm going to ",
    "let me ",
];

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

/// What makes an announcement wait for the user's answer (« dis-moi laquelle
/// et je vais l'ouvrir »).
pub(super) const WAITS_FOR_THE_USER: &[&str] = &[
    "dis-moi",
    "dis moi",
    "si tu ",
    "quand tu ",
    "dès que tu ",
    "tell me",
    "let me know",
    "if you ",
    "once you ",
    "when you ",
];

/// Words right before a claim that make it a condition or a reported
/// clause, not a claim (« Si je supprime… », « tu veux que je note »).
pub(super) const SUBORDINATORS: &[&str] = &["si", "que", "qu'", "if", "whether"];

/// How an answer says it cannot, when a tool might do it. The screen
/// refusals stay on the screen: « je ne vois pas de problème » is no refusal
/// (JAR-486).
pub(super) const REFUSAL_CLAIMS: &[&str] = &[
    "je ne peux pas",
    "je n'ai pas accès",
    "je ne vois pas d'écran",
    "je ne vois pas ton écran",
    "i can't",
    "i cannot",
    "i don't see a screen",
    "i don't see any screen",
    "i don't see your screen",
];
