//! The tools of the catalogue's services: their words for the user in each
//! language, and the effect they declare (`ToolEffect`).
//! (ADR-0132, ADR-0122). A lookup has no words; an unknown tool of a known
//! service keeps the generic receipt.

use crate::connection::{agenda, docs, gmail, outlook, sheets, slides};
use crate::plugin::card::CardFieldKind;
use crate::{ToolAsk, ToolEffect};

/// One field of a tool's card, as the service declares it.
pub(super) struct CardFieldDecl {
    pub(super) at: &'static str,
    pub(super) kind: CardFieldKind,
    pub(super) label: Option<(&'static str, &'static str)>,
}

const fn line(at: &'static str, en: &'static str, fr: &'static str) -> CardFieldDecl {
    CardFieldDecl {
        at,
        kind: CardFieldKind::Line,
        label: Some((en, fr)),
    }
}

const fn people(at: &'static str, en: &'static str, fr: &'static str) -> CardFieldDecl {
    CardFieldDecl {
        at,
        kind: CardFieldKind::People,
        label: Some((en, fr)),
    }
}

const fn text(at: &'static str) -> CardFieldDecl {
    CardFieldDecl {
        at,
        kind: CardFieldKind::Text,
        label: None,
    }
}

const MAIL_FIELDS: &[CardFieldDecl] = &[
    people("/to", "To", "À"),
    people("/cc", "Cc", "Copie"),
    people("/bcc", "Bcc", "Copie cachée"),
    line("/subject", "Subject", "Objet"),
    text("/body"),
];

const FORWARD_FIELDS: &[CardFieldDecl] = &[
    people("/to", "To", "À"),
    people("/cc", "Cc", "Copie"),
    people("/bcc", "Bcc", "Copie cachée"),
    text("/forwardText"),
];

/// An online change that asks by default and may be allowed for good.
const ONLINE_CHANGE: ToolEffect = ToolEffect {
    changes: true,
    reversible: true,
    leaves: true,
    ask: ToolAsk::Default,
};

/// An online change that asks each time and cannot be allowed for good.
const ONLINE_EACH_TIME: ToolEffect = ToolEffect {
    changes: true,
    reversible: false,
    leaves: true,
    ask: ToolAsk::EachTime,
};

/// One tool of a service, as the service declares it.
pub(super) struct Tool {
    pub(super) name: &'static str,
    /// Its short name for the activity and the step before it ran.
    pub(super) label: Option<(&'static str, &'static str)>,
    /// What was done.
    pub(super) receipt: Option<(&'static str, &'static str)>,
    /// What the tool declares, in neutral terms.
    pub(super) effect: ToolEffect,
    /// The fields of its card, in order.
    pub(super) card: &'static [CardFieldDecl],
}

const fn lookup(name: &'static str) -> Tool {
    Tool {
        name,
        label: None,
        receipt: None,
        effect: ONLINE_CHANGE,
        card: &[],
    }
}

const fn change(
    name: &'static str,
    label: (&'static str, &'static str),
    receipt: (&'static str, &'static str),
) -> Tool {
    Tool {
        name,
        label: Some(label),
        receipt: Some(receipt),
        effect: ONLINE_CHANGE,
        card: &[],
    }
}

const fn change_with_card(
    name: &'static str,
    label: (&'static str, &'static str),
    receipt: (&'static str, &'static str),
    card: &'static [CardFieldDecl],
) -> Tool {
    Tool {
        name,
        label: Some(label),
        receipt: Some(receipt),
        effect: ONLINE_CHANGE,
        card,
    }
}

const fn sent(
    name: &'static str,
    label: (&'static str, &'static str),
    receipt: (&'static str, &'static str),
    card: &'static [CardFieldDecl],
) -> Tool {
    Tool {
        name,
        label: Some(label),
        receipt: Some(receipt),
        effect: ONLINE_EACH_TIME,
        card,
    }
}

const fn asked_each_time(
    name: &'static str,
    label: (&'static str, &'static str),
    receipt: (&'static str, &'static str),
) -> Tool {
    Tool {
        name,
        label: Some(label),
        receipt: Some(receipt),
        effect: ONLINE_EACH_TIME,
        card: &[],
    }
}

/// Google Agenda's tools.
pub(super) const AGENDA: &[Tool] = &[
    lookup(agenda::GET_EVENT),
    lookup(agenda::LIST_CALENDARS),
    lookup(agenda::LIST_EVENTS),
    lookup(agenda::SEARCH_EVENTS),
    lookup(agenda::SUGGEST_TIME),
    change(
        agenda::CREATE_EVENT,
        ("Create an event", "Créer un événement"),
        ("Event created", "Événement créé"),
    ),
    change(
        agenda::UPDATE_EVENT,
        ("Change an event", "Modifier un événement"),
        ("Event changed", "Événement modifié"),
    ),
    asked_each_time(
        "delete_event",
        ("Delete an event", "Supprimer un événement"),
        ("Event deleted", "Événement supprimé"),
    ),
    change(
        agenda::RESPOND_TO_EVENT,
        ("Answer an invitation", "Répondre à une invitation"),
        ("Invitation answered", "Réponse à l'invitation envoyée"),
    ),
];

/// Gmail's tools.
pub(super) const GMAIL: &[Tool] = &[
    lookup(gmail::GET_DRAFT),
    lookup(gmail::GET_MESSAGE),
    lookup(gmail::GET_THREAD),
    lookup(gmail::LIST_DRAFTS),
    lookup(gmail::LIST_FILTERS),
    lookup(gmail::LIST_LABELS),
    lookup(gmail::SEARCH_THREADS),
    change_with_card(
        gmail::CREATE_DRAFT,
        ("Create a draft", "Créer un brouillon"),
        ("Draft created", "Brouillon créé"),
        MAIL_FIELDS,
    ),
    change(
        gmail::UPDATE_DRAFT,
        ("Change a draft", "Modifier un brouillon"),
        ("Draft changed", "Brouillon modifié"),
    ),
    sent(
        gmail::SEND_MESSAGE,
        ("Send an email", "Envoyer un mail"),
        ("Email sent", "Mail envoyé"),
        MAIL_FIELDS,
    ),
    asked_each_time(
        "reply",
        ("Answer an email", "Répondre à un mail"),
        ("Answer sent", "Réponse envoyée"),
    ),
    sent(
        gmail::FORWARD,
        ("Forward an email", "Transférer un mail"),
        ("Email forwarded", "Mail transféré"),
        FORWARD_FIELDS,
    ),
    change(
        gmail::CREATE_LABEL,
        ("Create a label", "Créer un libellé"),
        ("Label created", "Libellé créé"),
    ),
    change(
        gmail::UPDATE_LABEL,
        ("Change a label", "Modifier un libellé"),
        ("Label changed", "Libellé modifié"),
    ),
    asked_each_time(
        gmail::CREATE_FILTER,
        ("Create an email filter", "Créer un filtre de mails"),
        ("Email filter created", "Filtre de mails créé"),
    ),
    change(
        gmail::UPDATE_MESSAGE_LABELS,
        ("Change an email's labels", "Changer les libellés d'un mail"),
        ("Email labels changed", "Libellés du mail changés"),
    ),
    change(
        gmail::LABEL_MESSAGE,
        ("Label an email", "Ajouter un libellé à un mail"),
        ("Email labelled", "Libellé ajouté au mail"),
    ),
    change(
        gmail::LABEL_THREAD,
        (
            "Label a conversation",
            "Ajouter un libellé à une conversation",
        ),
        ("Conversation labelled", "Libellé ajouté à la conversation"),
    ),
    change(
        gmail::UNLABEL_MESSAGE,
        (
            "Remove a label from an email",
            "Retirer un libellé d'un mail",
        ),
        ("Label removed from the email", "Libellé retiré du mail"),
    ),
    change(
        gmail::UNLABEL_THREAD,
        (
            "Remove a label from a conversation",
            "Retirer un libellé d'une conversation",
        ),
        (
            "Label removed from the conversation",
            "Libellé retiré de la conversation",
        ),
    ),
    change(
        gmail::MARK_MESSAGE_SPAM,
        ("Mark an email as spam", "Signaler un mail comme spam"),
        ("Email marked as spam", "Mail signalé comme spam"),
    ),
    change(
        gmail::MARK_THREAD_SPAM,
        (
            "Mark a conversation as spam",
            "Signaler une conversation comme spam",
        ),
        (
            "Conversation marked as spam",
            "Conversation signalée comme spam",
        ),
    ),
    change(
        gmail::UNMARK_MESSAGE_SPAM,
        ("Take an email out of spam", "Sortir un mail des spams"),
        ("Email taken out of spam", "Mail sorti des spams"),
    ),
    change(
        gmail::UNMARK_THREAD_SPAM,
        (
            "Take a conversation out of spam",
            "Sortir une conversation des spams",
        ),
        (
            "Conversation taken out of spam",
            "Conversation sortie des spams",
        ),
    ),
    asked_each_time(
        gmail::TRASH_MESSAGE,
        (
            "Move an email to the trash",
            "Mettre un mail à la corbeille",
        ),
        ("Email moved to the trash", "Mail mis à la corbeille"),
    ),
    asked_each_time(
        gmail::TRASH_THREAD,
        (
            "Move a conversation to the trash",
            "Mettre une conversation à la corbeille",
        ),
        (
            "Conversation moved to the trash",
            "Conversation mise à la corbeille",
        ),
    ),
    asked_each_time(
        gmail::UNTRASH_MESSAGE,
        (
            "Take an email out of the trash",
            "Sortir un mail de la corbeille",
        ),
        ("Email taken out of the trash", "Mail sorti de la corbeille"),
    ),
    asked_each_time(
        gmail::UNTRASH_THREAD,
        (
            "Take a conversation out of the trash",
            "Sortir une conversation de la corbeille",
        ),
        (
            "Conversation taken out of the trash",
            "Conversation sortie de la corbeille",
        ),
    ),
];

/// Google Drive's tools.
pub(super) const DRIVE: &[Tool] = &[
    lookup("get_file_metadata"),
    lookup("list_recent_files"),
    lookup("read_file_content"),
    lookup("search_files"),
    change(
        "create_file",
        ("Create a file", "Créer un fichier"),
        ("File created", "Fichier créé"),
    ),
    change(
        "copy_file",
        ("Copy a file", "Copier un fichier"),
        ("File copied", "Fichier copié"),
    ),
    change(
        "update_file",
        ("Change a file", "Modifier un fichier"),
        ("File changed", "Fichier modifié"),
    ),
    asked_each_time(
        "share_file",
        ("Share a file", "Partager un fichier"),
        ("File shared", "Fichier partagé"),
    ),
    asked_each_time(
        "trash_file",
        (
            "Move a file to the trash",
            "Mettre un fichier à la corbeille",
        ),
        ("File moved to the trash", "Fichier mis à la corbeille"),
    ),
];

/// Google Sheets' tools.
pub(super) const SHEETS: &[Tool] = &[
    lookup(sheets::GET_SPREADSHEET),
    lookup("get_values"),
    change(
        sheets::APPEND_VALUES,
        (
            "Add rows to a spreadsheet",
            "Ajouter des lignes à un tableau",
        ),
        (
            "Rows added to the spreadsheet",
            "Lignes ajoutées au tableau",
        ),
    ),
    change(
        sheets::UPDATE_VALUES,
        ("Write in a spreadsheet", "Écrire dans un tableau"),
        (
            "Cells written in the spreadsheet",
            "Cases écrites dans le tableau",
        ),
    ),
    asked_each_time(
        sheets::UPDATE_FORMULAS,
        (
            "Write formulas in a spreadsheet",
            "Écrire des formules dans un tableau",
        ),
        (
            "Formulas written in the spreadsheet",
            "Formules écrites dans le tableau",
        ),
    ),
    asked_each_time(
        sheets::BATCH_CLEAR_VALUES,
        (
            "Empty cells of a spreadsheet",
            "Vider des cases d'un tableau",
        ),
        (
            "Cells of the spreadsheet emptied",
            "Cases du tableau vidées",
        ),
    ),
];

/// Google Docs' tools.
pub(super) const DOCS: &[Tool] = &[
    lookup(docs::READ_DOC),
    change(
        docs::APPEND_TO_DOC,
        ("Add text to a document", "Ajouter du texte à un document"),
        ("Text added to the document", "Texte ajouté au document"),
    ),
    asked_each_time(
        docs::REPLACE_IN_DOC,
        (
            "Replace text in a document",
            "Remplacer du texte dans un document",
        ),
        (
            "Replacement run in the document",
            "Remplacement effectué dans le document",
        ),
    ),
];

/// Google Slides' tools.
pub(super) const SLIDES: &[Tool] = &[
    lookup(slides::READ_PRESENTATION),
    lookup(slides::READ_SLIDE_PAGE),
    change(
        slides::ADD_SLIDE,
        (
            "Add a slide to a presentation",
            "Ajouter une diapo à une présentation",
        ),
        (
            "Slide added to the presentation",
            "Diapo ajoutée à la présentation",
        ),
    ),
    asked_each_time(
        slides::REPLACE_IN_SLIDES,
        (
            "Replace text in a presentation",
            "Remplacer du texte dans une présentation",
        ),
        (
            "Replacement run in the presentation",
            "Remplacement effectué dans la présentation",
        ),
    ),
];

/// Outlook's tools.
pub(super) const OUTLOOK: &[Tool] = &[
    lookup(outlook::SEARCH_MESSAGES),
    lookup(outlook::GET_MESSAGE),
    change_with_card(
        outlook::CREATE_DRAFT,
        ("Create a draft", "Créer un brouillon"),
        ("Draft created", "Brouillon créé"),
        MAIL_FIELDS,
    ),
    sent(
        outlook::SEND_MESSAGE,
        ("Send an e-mail", "Envoyer un mail"),
        ("E-mail sent", "Mail envoyé"),
        MAIL_FIELDS,
    ),
];

/// Outlook Calendar's tools.
pub(super) const OUTLOOK_CALENDAR: &[Tool] = &[
    lookup(outlook::LIST_EVENTS),
    lookup(outlook::GET_EVENT),
    asked_each_time(
        outlook::CREATE_EVENT,
        ("Create an event", "Créer un événement"),
        ("Event created", "Événement créé"),
    ),
    asked_each_time(
        outlook::UPDATE_EVENT,
        ("Change an event", "Modifier un événement"),
        ("Event changed", "Événement modifié"),
    ),
];
