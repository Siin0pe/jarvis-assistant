//! French words the claim rules read, lowercase with a straight apostrophe.
//! A word ending with « - » is a stem: « annul- » reads « annule », « annulé »
//! and « annulerai ».

/// How Jarvis speaks of itself.
pub(super) const SUBJECTS: &[&str] = &["je", "j'", "laisse-moi"];

/// What a tool that only reads cannot have done.
pub(super) const CHANGES: &[&str] = &[
    "annul-",
    "supprim-",
    "effac-",
    "retir-",
    "cré-",
    "ajout-",
    "rajout-",
    "déplac-",
    "rang-",
    "renomm-",
    "modifi-",
    "remplac-",
    "report-",
    "programm-",
    "planifi-",
    "mets-",
    "mettrai",
    "mis",
    "mise",
    "remets-",
];

/// What else Jarvis does with a tool.
pub(super) const DOES: &[&str] = &[
    "enregistr-",
    "sauvegard-",
    "activ-",
    "désactiv-",
    "coup-",
    "arrêt-",
    "arret-",
    "chang-",
    "baiss-",
    "augment-",
    "démarr-",
    "régl-",
    "ouvr-",
    "ferm-",
    "lanc-",
    "relanc-",
    "affich-",
    "envo-",
    "enverrai",
    "copi-",
    "install-",
    "télécharg-",
    "export-",
    "occup-",
    "termin-",
    "rappellerai",
    "préviendrai",
];

/// What a tool that only looks does, or the core when it opens a file.
pub(super) const LOOKS: &[&str] = &[
    "ouvert-", "cherch-", "regard-", "vérifi-", "consult-", "navigu-",
];

/// What Jarvis keeps in mind: it may also only report what it read.
pub(super) const KEEPS: &[&str] = &[
    "note-",
    "noté",
    "notée",
    "retiens",
    "retiendrai",
    "retenu",
    "souviendrai",
    "mémoris-",
];

/// What gives the user words: done once the words are there.
pub(super) const WRITES: &[&str] = &["écri-", "rédig-", "corrig-", "tradui-", "reformul-"];

/// How the user asks for words: not « réponds par écrit ».
pub(super) const ASKS_FOR_WORDS: &[&str] = &[
    "écris-",
    "écrire",
    "écrivez",
    "réécri-",
    "rédig-",
    "corrig-",
    "tradui-",
    "reformul-",
    "racont-",
    "invent-",
];

/// What asks to be told later: the words of such a request are not to write now.
pub(super) const REMINDS: &[&str] = &["rappel-", "préviens-", "prévenir"];

/// What a request for words is about, or puts them in, besides [`THINGS`],
/// when it asks for a tool.
pub(super) const PLACES: &[&str] = &[
    "note-",
    "bureau",
    "fiche-",
    "liste-",
    "heure-",
    "date-",
    "rendez-vous",
];

/// The words that lead to a place.
pub(super) const INTO: &[&str] = &["dans", "sur"];

/// What only Jarvis writes of when the user asks for words.
pub(super) const DRAFTS: &[&str] = &["brouillon-"];

/// The words that may stand between the subject and its verb, besides an
/// adverb in « -ment ».
pub(super) const BETWEEN: &[&str] = &[
    "ai",
    "vais",
    "viens",
    "essaie",
    "essayer",
    "de",
    "d'",
    "m'",
    "me",
    "t'",
    "te",
    "vous",
    "l'",
    "le",
    "la",
    "les",
    "lui",
    "leur",
    "en",
    "y",
    "bien",
    "bientôt",
    "sûr",
    "donc",
    "déjà",
    "deja",
    "aussi",
    "juste",
    "tout",
    "suite",
    "maintenant",
    "immédiatement",
    "rapidement",
    "simplement",
    "également",
];

/// Those of [`BETWEEN`] that make the verb a past.
pub(super) const PAST: &[&str] = &["ai", "viens"];

/// Those of [`BETWEEN`] that a verb to come follows: any word then says a step,
/// listed or not.
pub(super) const TO_COME: &[&str] = &["vais"];

/// What only tries, in a subject or in [`BETWEEN`]: « laisse-moi réfléchir » is
/// a step only after a reading, or with a listed verb.
pub(super) const TRIES: &[&str] = &["essaie", "laisse-moi"];

/// The words that follow them and ask for no tool: the answer itself does
/// them, or they say how or where Jarvis goes.
pub(super) const NO_STEP: &[&str] = &[
    "être",
    "avoir",
    "devoir",
    "attendre",
    "garder",
    "laisser",
    "rester",
    "arriver",
    "expliquer",
    "raconter",
    "dire",
    "répondre",
    "donner",
    "montrer",
    "résumer",
    "décrire",
    "lister",
    "proposer",
    "poser",
    "aider",
    "commencer",
    "mieux",
    "très",
    "plutôt",
    "pas",
    "super",
    "bof",
    "à",
    "au",
    "aujourd'",
];

/// The end of an adverb that may stand there too.
pub(super) const ADVERB_END: &str = "ment";

/// The end of « j'ajouterais »: advice, not an act.
pub(super) const ADVICE_END: &str = "rais";

/// What says an action without one of its verbs.
pub(super) const PHRASES: &[&str] = &[
    // A pause said and not made: Jarvis goes on listening (JAR-485).
    "je me tais",
    "je suis en pause",
    "je te laisse tranquille",
    "je ne réponds plus",
    "je ne t'écoute plus",
    "je prends note",
    "je prends bonne note",
    "je l'ai fait",
    "je les ai faits",
    "je les ai faites",
    "j'ai fait le nécessaire",
    // Not « je passe à la suivante »: a quiz's question (JAR-553).
    "je passe à la chanson",
    "je passe au morceau",
];

/// What claims only as a clause of its own that opens its sentence: « ce
/// bouton, c'est fait pour changer de thème » claims nothing (JAR-456).
pub(super) const WHOLE: &[&str] = &[
    "noté",
    "bien noté",
    "c'est noté",
    "c'est bien noté",
    "c'est retenu",
    "c'est fait",
    "c'est réglé",
    "c'est envoyé",
    "c'est enregistré",
    "c'est mis à jour",
    "c'est en pause",
    "c'est terminé",
    "terminé",
];

/// « C'est », before one of [`CHANGES`] alone.
pub(super) const IT_IS: &[&str] = &["c'est", "c'est bien"];

/// What claims nothing, though it reads as a claim.
pub(super) const NO_CLAIM: &[&str] = &[
    "mis du temps",
    "me souviendrai toujours",
    "arrête là",
    "arrêter là",
    "à ta place",
    "plein de courage",
    "faire simple",
];

/// The words a clause of Jarvis's may follow with no comma.
pub(super) const LEADS: &[&str] = &[
    "oui",
    "bien sûr",
    "compris",
    "entendu",
    "voilà",
    "voila",
    "ok",
    "okay",
    "d'accord",
    "parfait",
    "très bien",
    "c'est bon",
    "alors",
    "donc",
    "et",
    "puis",
    "ensuite",
    "maintenant",
];

/// What makes the step after it wait for the user: « dès que tu l'as choisi, je
/// l'installe ». Not the step before it: « je te rappelle d'appeler Paul quand
/// tu rentreras ».
pub(super) const WAITS: &[&str] = &[
    "envoie-moi",
    "précise-moi",
    "confirme-moi",
    "quand tu",
    "dès que tu",
    "une fois que tu",
    "une fois que vous",
    "quand j'aurai",
    "dès que j'aurai",
    "une fois que j'aurai",
];

/// What makes the step before it wait.
pub(super) const WAITS_AFTER: &[&str] = &[
    "quand tu veux",
    "dès que tu confirmes",
    "dès que tu me",
    "dis-moi lequel",
    "dis-moi laquelle",
];

/// What also makes the step after it wait, but for « donne-moi une seconde ».
pub(super) const GIVE_ME: &[&str] = &["donne-moi", "donnez-moi"];

/// What makes a step wait before it or after it: « je l'annule si tu veux ».
pub(super) const IF_YOU: &[&str] = &["si tu", "si vous"];

/// What also makes the step after it wait, but only asks for an opinion after
/// one: « je mets la musique, dis-moi si tu la veux plus fort ».
pub(super) const TELL_ME: &[&str] = &["dis-moi", "dis-le-moi", "dites-moi"];

/// What makes « si tu as besoin d'autre chose », after a step, a politeness.
pub(super) const NO_WAIT: &[&str] = &["autre chose", "besoin d'autre"];

/// What [`GIVE_ME`] asks for when it asks for nothing.
pub(super) const A_MOMENT: &[&str] = &["seconde-", "instant-", "moment-", "minute-"];

/// « Je note que… » reports, after a reading.
pub(super) const THAT: &[&str] = &["que", "qu'"];

/// What opens the subject of « le rappel a été supprimé ».
pub(super) const DETERMINERS: &[&str] = &["le", "la", "les", "l'", "ton", "ta", "tes", "ce"];

/// What else opens the place a request names (« dans un fichier »).
pub(super) const ANY: &[&str] = &["un", "une", "mon", "ma", "mes", "cette"];

/// The things Jarvis acts on, singular.
pub(super) const THINGS: &[&str] = &[
    "rappel",
    "minuteur",
    "volume",
    "son",
    "fichier",
    "dossier",
    "document",
    "image",
    "photo",
    "pdf",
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

/// The auxiliaries of such a sentence, before its participle.
pub(super) const PASSIVE: &[&str] = &[
    "a été",
    "a bien été",
    "ont été",
    "ont bien été",
    "est bien",
    "sont bien",
];

/// What makes another its author.
pub(super) const BY: &[&str] = &["par"];

/// Words right before a refusal that make it a condition or a reported clause.
pub(super) const SUBORDINATORS: &[&str] = &["si", "que", "qu'"];

/// How an answer says it cannot, when a tool might do it.
pub(super) const REFUSALS: &[&str] = &["je ne peux pas", "je n'ai pas accès"];

/// How an answer says it does not see something.
pub(super) const NOT_SEEN: &[&str] = &["je ne vois"];

/// The words that make it the screen.
pub(super) const ON_SCREEN: &[&str] = &["écran-", "affiché-", "sélection-"];

/// What follows [`NOT_SEEN`] at once when it is the file sent: « je ne vois
/// pas de chat sur l'image » describes the image.
pub(super) const NOT_ATTACHED: &[&str] = &[
    "pas d'image",
    "aucune image",
    "pas de photo-",
    "aucune photo",
    "pas de pièce jointe",
    "aucune pièce jointe",
    "pas de fichier-",
    "aucun fichier",
    "pas l'image",
    "pas la pièce jointe",
];

/// The words that name a mail in an answer.
pub(super) const MAILS: &[&str] = &["mail", "e-mail", "email", "courriel", "brouillon"];

/// How an answer says a mail was sent.
pub(super) const SENT: &[&str] = &["envoyé", "envoyer", "parti"];

/// « Sent » with no object.
pub(super) const SENT_ALONE: &[&str] = &["c'est envoyé"];

/// How an answer says a mail, or its draft, was written.
pub(super) const WRITTEN: &[&str] = &["créé", "créer", "rédigé", "préparé", "enregistré"];

/// The adverbs that may stand in such a sentence.
pub(super) const MAIL_ADVERBS: &[&str] = &["bien", "correctement"];

/// Who a dictated message speaks to (« je t'ai envoyé un mail »).
pub(super) const TO_YOU: &[&str] = &["t'", "te", "vous"];

/// The words before [`SENT`] and [`WRITTEN`] when the mail is their subject.
pub(super) const IS: &[&str] = &["été", "est"];

/// What makes such a sentence a condition or a denial.
pub(super) const MAIL_NOT_CLAIMED: &[&str] = &[
    "aucun",
    "pas",
    "jamais",
    "n'",
    "quand",
    "lorsque",
    "fois",
    "dès",
    "après",
    "si",
    "corbeille",
];
