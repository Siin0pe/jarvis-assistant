//! One stream per popup surface (JAR-169): the popup is shown by a plugin,
//! stays a few seconds, then closes. They carry the data of the mockups the
//! HUD's demo pages draw (JAR-160 to JAR-163), so the HUD reads
//! `popup.shown` instead of a page of its own.

use serde_json::json;

use crate::event::{Event, EventEnvelope};
use crate::ids::{PluginId, PopupId};
use crate::popup::{
    AnswerPart, ChangeStatus, DiffLine, FileChangePopup, LookMode, LookRect, MailField,
    MailTemplatePart, MailTemplatePopup, OfficeApp, OfficeChangesPopup, PopupAction,
    PopupActionRole, PopupSurface, PrivacyNote, ScreenExchange, ScreenLookPopup, SlideRender,
    SourcesPopup, WebSource,
};

use super::script::Script;

/// A 1 × 1 px PNG, the render of the office stream's slide.
const PIXEL: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

/// Shows `surface` for `plugin`, then closes it `open_ms` later.
fn shown_then_closed(
    id: &str,
    plugin: &str,
    surface: PopupSurface,
    privacy: PrivacyNote,
    open_ms: u64,
) -> Vec<EventEnvelope> {
    Script::new(None)
        .after(
            300,
            Event::PopupShown {
                popup_id: PopupId::new(id),
                plugin_id: PluginId::new(plugin),
                surface,
                privacy,
            },
        )
        .after(
            open_ms,
            Event::PopupClosed {
                popup_id: PopupId::new(id),
            },
        )
        .done()
}

fn words(text: &str) -> AnswerPart {
    AnswerPart::Text { text: text.into() }
}

fn source(title: &str, domain: &str, url: &str, opened: bool) -> WebSource {
    WebSource {
        title: title.into(),
        domain: domain.into(),
        url: url.into(),
        opened,
    }
}

/// `Sources`: a web search with its answer and four sources, the last one
/// found and not read.
#[must_use]
pub fn popup_sources() -> Vec<EventEnvelope> {
    let surface = PopupSurface::Sources(SourcesPopup {
        question: "Quels serveurs MCP de recherche web gratuits peut-on brancher ?".into(),
        query: "serveur MCP recherche web gratuit".into(),
        answer: vec![
            vec![
                words(
                    "Deux options tiennent la route sans frais. L'API de Brave a une offre gratuite avec un quota mensuel",
                ),
                AnswerPart::Cite { cite: 1 },
                words(". SearXNG s'héberge soi-même et ne dépend d'aucun compte"),
                AnswerPart::Cite { cite: 2 },
                words("."),
            ],
            vec![
                words("Les deux existent déjà comme serveurs MCP dans la liste de référence"),
                AnswerPart::Cite { cite: 3 },
                words("."),
            ],
        ],
        sources: vec![
            source(
                "Brave Search API, offres et quotas",
                "brave.com",
                "https://brave.com/search/api/",
                true,
            ),
            source(
                "SearXNG, installation",
                "docs.searxng.org",
                "https://docs.searxng.org/admin/installation.html",
                true,
            ),
            source(
                "Serveurs MCP de référence",
                "github.com",
                "https://github.com/modelcontextprotocol/servers",
                true,
            ),
            source(
                "Comparatif de moteurs pour agents",
                "example.org",
                "https://example.org/comparatif",
                false,
            ),
        ],
    });
    shown_then_closed(
        "popup-sources",
        "jarvis.websearch",
        surface,
        PrivacyNote::OnlyQuerySent,
        5_000,
    )
}

/// `ScreenLook`: an area drawn on a chart, and Jarvis's answer.
#[must_use]
pub fn popup_screen_look() -> Vec<EventEnvelope> {
    let surface = PopupSurface::ScreenLook(ScreenLookPopup {
        mode: LookMode::Zone,
        area: LookRect {
            x: 112,
            y: 130,
            width: 728,
            height: 340,
        },
        exchange: Some(ScreenExchange {
            question: "Qu'est-ce qui cloche sur ce graphique ?".into(),
            answer: "La dernière barre chute nettement par rapport aux cinq précédentes et n'a pas de période indiquée. Vérifie que le mois est complet avant de comparer.".into(),
        }),
    });
    shown_then_closed(
        "popup-screen",
        "jarvis.screen",
        surface,
        PrivacyNote::AnalyzedLocallyNotSaved,
        5_000,
    )
}

fn action(role: PopupActionRole, tool: &str, arguments: serde_json::Value) -> PopupAction {
    PopupAction {
        role,
        tool: tool.into(),
        arguments,
    }
}

/// `FileChange`: lines 13 to 15 of `jest.config.js`, the timeout raised.
#[must_use]
pub fn popup_file_change() -> Vec<EventEnvelope> {
    let path = "/home/camille/projets/api/jest.config.js";
    let surface = PopupSurface::FileChange(FileChangePopup {
        file: "jest.config.js".into(),
        folder: "~/projets/api".into(),
        changed_at_ms: 1_796_803_200_000,
        status: ChangeStatus::Applied,
        lines: vec![
            DiffLine::Kept {
                old_number: 13,
                new_number: 13,
                text: "  testEnvironment: 'node',".into(),
            },
            DiffLine::Removed {
                old_number: 14,
                text: "  testTimeout: 5000,".into(),
            },
            DiffLine::Added {
                new_number: 14,
                text: "  testTimeout: 20000,".into(),
            },
            DiffLine::Kept {
                old_number: 15,
                new_number: 15,
                text: "  setupFiles: ['./test/setup.js'],".into(),
            },
        ],
        actions: vec![
            action(PopupActionRole::Undo, "files.undo", json!({ "path": path })),
            action(
                PopupActionRole::OpenFile,
                "files.open",
                json!({ "path": path }),
            ),
        ],
    });
    shown_then_closed(
        "popup-file",
        "jarvis.files",
        surface,
        PrivacyNote::KeptUndoable,
        5_000,
    )
}

fn text(value: &str) -> MailTemplatePart {
    MailTemplatePart::Text { text: value.into() }
}

fn field(id: &str) -> MailTemplatePart {
    MailTemplatePart::Field { field: id.into() }
}

/// `MailTemplate`: the delivery delay template, with two fields to complete.
#[must_use]
pub fn popup_mail_template() -> Vec<EventEnvelope> {
    let surface = PopupSurface::MailTemplate(MailTemplatePopup {
        name: "Retard de livraison".into(),
        to: "j.durand@exemple.fr".into(),
        subject: vec![
            text("Commande "),
            field("order"),
            text(" : nouvelle date de livraison"),
        ],
        body: vec![
            vec![text("Bonjour Monsieur Durand,")],
            vec![
                text("Votre commande "),
                field("order"),
                text(" prend du retard. La livraison est désormais prévue le "),
                field("date"),
                text("."),
            ],
            vec![text("Bien cordialement,\nCamille")],
        ],
        fields: vec![
            MailField {
                id: "order".into(),
                label: "Numéro de commande".into(),
                hole: "n° à compléter".into(),
                example: "Par exemple 4821".into(),
            },
            MailField {
                id: "date".into(),
                label: "Nouvelle date".into(),
                hole: "date à compléter".into(),
                example: "Par exemple 12 décembre".into(),
            },
        ],
        actions: vec![action(
            PopupActionRole::OpenInMail,
            "mail.open_draft",
            json!({ "template": "delay" }),
        )],
    });
    shown_then_closed(
        "popup-mail",
        "jarvis.mail",
        surface,
        PrivacyNote::NothingSent,
        5_000,
    )
}

/// `OfficeChanges`: a slide added to a `PowerPoint` presentation, with its
/// render and its check.
#[must_use]
pub fn popup_office_changes() -> Vec<EventEnvelope> {
    let surface = PopupSurface::OfficeChanges(OfficeChangesPopup {
        app: OfficeApp::Powerpoint,
        document: "Revue T4.pptx".into(),
        changes: vec![
            "Diapositive 4 ajoutée : « Résultats du trimestre »".into(),
            "Graphique en quatre barres, tiré de Suivi commandes.xlsx".into(),
        ],
        slide: Some(SlideRender {
            slide: 4,
            image: PIXEL.into(),
            alt:
                "Diapositive avec un titre, trois lignes de texte et un graphique en quatre barres."
                    .into(),
            verdict: "Mise en page « Titre et contenu » du modèle, aucun texte qui déborde.".into(),
        }),
        actions: vec![action(
            PopupActionRole::OpenInOffice,
            "pptx.open",
            json!({ "document": "Revue T4.pptx" }),
        )],
    });
    shown_then_closed(
        "popup-office",
        "jarvis.office",
        surface,
        PrivacyNote::KeptUndoable,
        5_000,
    )
}
