//! A history to browse in the HUD's demo mode (JAR-156): past
//! conversations recorded in a [`MockSessionStore`], and the answers the
//! store gives to every `history.list` and `history.get` the history screen
//! sends while it is scrolled and searched. `cargo test` writes each set as
//! a JSON fixture under `fixtures/exchanges/`; the demo answers a command
//! with the outcome recorded for that exact command, never with one written
//! by hand.

use serde::Serialize;
use serde_json::json;

use super::MockSessionStore;
use super::outcomes;
use crate::command::{Command, CommandError, CommandOutcome};
use crate::history::{HistoryCursor, HistoryQuery, PageSize, SessionHead};
use crate::ids::{ModelProfileId, PluginId, SessionId, ToolCallId, TurnId};
use crate::permission::Decision;
use crate::tool::{ToolCall, ToolContent, ToolResult};
use crate::traits::SessionStore;
use crate::turn::{Turn, TurnStatus, UserInput};
use crate::voice::Lang;

/// The demo's « now »: Monday 7 December 2026, 10:15 in Paris (09:15 UTC),
/// in milliseconds since the Unix epoch. The demo's today and yesterday are
/// read from it, never from the machine's clock.
pub const DEMO_NOW_MS: u64 = 1_796_634_900_000;

/// Sessions per `history.list` page: the history screen's
/// `HISTORY_PAGE_SIZE` (`crates/jarvis-shell/src/lib/history/list.svelte.ts`),
/// checked by the HUD's tests.
pub const DEMO_PAGE_SIZE: u32 = 20;

/// The searches the demo answers: each prefix of « build », as the history
/// GIF types it, and a text no request contains.
pub const DEMO_QUERIES: [&str; 6] = ["b", "bu", "bui", "buil", "build", "xyz"];

const HOUR_MS: u64 = 3_600_000;
const DAY_MS: u64 = 24 * HOUR_MS;
/// Midnight in Paris on the demo's day (23:00 UTC the day before).
const DEMO_MIDNIGHT_MS: u64 = DEMO_NOW_MS - 10 * HOUR_MS - 15 * 60_000;

/// One command and the answer the core gives to it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Exchange {
    /// The command, as the HUD sends it.
    pub command: Command,
    /// The core's answer.
    pub outcome: CommandOutcome,
}

/// A demo history: its « now » and every exchange it answers.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Exchanges {
    /// The demo's now, in milliseconds since the Unix epoch.
    pub now_ms: u64,
    /// The commands answered, each with its answer.
    pub exchanges: Vec<Exchange>,
}

/// A past conversation of the demo: when, what was asked, what was done.
struct Past {
    days_ago: u64,
    hour: u64,
    minute: u64,
    request: &'static str,
    actions: &'static [(&'static str, Decision)],
    answer: &'static str,
    status: TurnStatus,
}

const fn past(
    days_ago: u64,
    hour: u64,
    minute: u64,
    request: &'static str,
    answer: &'static str,
) -> Past {
    Past {
        days_ago,
        hour,
        minute,
        request,
        actions: &[],
        answer,
        status: TurnStatus::Done,
    }
}

/// The demo's conversations, newest first, as the mockup's
/// `Historique.dc.html` begins.
const PASTS: &[Past] = &[
    Past {
        actions: &[
            ("Lire l'état du dernier build", Decision::Allow),
            ("Ouvrir logs/test.log", Decision::Allow),
            ("Lancer « npm test »", Decision::Ask),
        ],
        ..past(
            0,
            9,
            42,
            "Cherche les derniers résultats du build et résume-moi les erreurs.",
            "Le dernier build a échoué sur deux tests d'intégration, tous deux sur le délai de connexion à la base. Relancés avec 20 secondes de délai, ils passent.",
        )
    },
    Past {
        actions: &[("Ouvrir ventes-2026.xlsx", Decision::Allow)],
        ..past(
            0,
            8,
            57,
            "Affiche le graphique des ventes à l'écran.",
            "Voilà les ventes de l'année, mois par mois : novembre est le meilleur mois.",
        )
    },
    past(
        1,
        17,
        20,
        "Rédige une relance pour un retard de livraison.",
        "Voici un brouillon poli et ferme, qui rappelle la date promise et demande une nouvelle date.",
    ),
    past(
        1,
        11,
        3,
        "Quels serveurs de recherche gratuits existent ?",
        "SearXNG et YaCy se lancent sur ton ordinateur ; les deux sont libres.",
    ),
    Past {
        status: TurnStatus::Interrupted,
        ..past(
            1,
            9,
            15,
            "Lis-moi la météo de la semaine à Lyon.",
            "Lundi, nuageux, 6 degrés ; mardi,",
        )
    },
    past(
        2,
        18,
        40,
        "Pourquoi le build de la branche principale est-il si lent ?",
        "La compilation des dépendances n'est plus en cache depuis la mise à jour de la chaîne d'outils.",
    ),
    past(
        2,
        16,
        2,
        "Combien de temps pour cuire des œufs mollets ?",
        "Six minutes dans l'eau bouillante, puis de l'eau froide.",
    ),
    past(
        2,
        10,
        31,
        "Traduis « délai de livraison » en anglais.",
        "« Delivery time », ou « lead time » dans un contexte industriel.",
    ),
    past(
        3,
        21,
        12,
        "Mets un minuteur de vingt minutes.",
        "Minuteur lancé : je te préviens dans vingt minutes.",
    ),
    past(
        3,
        14,
        48,
        "Résume le document ouvert en trois points.",
        "Le budget augmente, le calendrier glisse d'un mois, deux postes sont à pourvoir.",
    ),
    Past {
        actions: &[("Lire notes/réunion.md", Decision::Allow)],
        ..past(
            3,
            9,
            5,
            "Qu'est-ce qu'on a décidé à la réunion de lundi ?",
            "De livrer la version bêta le 15 et de garder la réunion du lundi.",
        )
    },
    past(
        4,
        19,
        27,
        "Trouve une recette avec des poireaux et du riz.",
        "Un risotto aux poireaux : 300 g de riz, trois poireaux, un bouillon de légumes.",
    ),
    past(
        4,
        12,
        10,
        "Convertis 72 degrés Fahrenheit en Celsius.",
        "72 °F font environ 22 °C.",
    ),
    past(
        5,
        20,
        3,
        "Quels sont mes rendez-vous de demain ?",
        "Je ne vois pas ton agenda : ce plugin n'est pas installé.",
    ),
    past(
        5,
        15,
        36,
        "Explique la différence entre un thread et un processus.",
        "Un processus a sa propre mémoire ; ses threads la partagent.",
    ),
    past(
        6,
        17,
        51,
        "Relance le build de la documentation.",
        "Fait : la documentation se construit sans avertissement.",
    ),
    past(
        6,
        10,
        22,
        "Écris un message d'anniversaire pour Claire.",
        "Joyeux anniversaire, Claire ! Que cette année t'apporte de beaux projets.",
    ),
    past(
        7,
        18,
        9,
        "Combien de jours jusqu'à Noël ?",
        "Dix-huit jours.",
    ),
    past(
        7,
        9,
        44,
        "Ouvre le dossier des factures.",
        "Le dossier des factures est ouvert.",
    ),
    past(
        8,
        16,
        30,
        "Donne-moi une idée de cadeau pour un collègue.",
        "Un bon carnet et un stylo, ou un livre qu'il cite souvent.",
    ),
    past(
        8,
        11,
        58,
        "Vérifie l'orthographe de ce paragraphe.",
        "Deux accords à corriger : « les données reçues », « elle s'est rendu compte ».",
    ),
    past(
        9,
        19,
        14,
        "Quelle heure est-il à Tokyo ?",
        "Il est 3 h 14 du matin à Tokyo.",
    ),
    past(
        9,
        8,
        47,
        "Planifie ma matinée de travail.",
        "Mails jusqu'à 9 h 30, la revue de code ensuite, la réunion à 11 h.",
    ),
    past(
        10,
        17,
        3,
        "Compare deux forfaits de téléphone.",
        "Le second coûte 4 € de plus pour 80 Go de plus : rentable si tu dépasses 20 Go.",
    ),
    past(
        10,
        13,
        25,
        "Cherche pourquoi le build Windows échoue sur l'éditeur de liens.",
        "Une bibliothèque est liée avec un autre runtime C : l'avertissement LNK4098 le dit.",
    ),
    past(
        11,
        20,
        40,
        "Propose un titre pour mon article.",
        "« Un assistant qui reste chez vous ».",
    ),
    past(
        11,
        9,
        18,
        "Rappelle-moi d'appeler Paul à 15 h.",
        "C'est noté : je te le rappelle à 15 h.",
    ),
    past(
        12,
        18,
        55,
        "Comment nettoyer le cache de npm ?",
        "npm cache clean --force, puis npm install.",
    ),
    past(
        12,
        14,
        7,
        "Résume l'actualité du jour.",
        "Je n'ai pas accès à internet : je ne peux pas lire l'actualité.",
    ),
    past(
        13,
        21,
        30,
        "Joue une musique calme.",
        "Je ne peux pas encore lancer de musique.",
    ),
    past(13, 10, 2, "Combien fait 17 % de 2 450 ?", "416,50."),
    past(
        14,
        16,
        44,
        "Écris un courriel pour décaler la réunion.",
        "Voici un message court qui propose jeudi ou vendredi matin.",
    ),
    past(
        14,
        9,
        12,
        "Quels fichiers ont changé hier ?",
        "Trois fichiers du dossier src ont changé.",
    ),
    past(
        15,
        19,
        1,
        "Lis-moi ce que j'ai noté sur le projet Atlas.",
        "Tu as noté de vérifier le budget et d'appeler le fournisseur.",
    ),
    past(
        16,
        11,
        33,
        "Donne-moi un synonyme de « rapide ».",
        "Prompt, vif, expéditif.",
    ),
    past(
        17,
        17,
        26,
        "Combien pèse le dossier Téléchargements ?",
        "12,4 Go, dont 9 Go de vidéos.",
    ),
    past(
        18,
        10,
        50,
        "Liste les tâches de la semaine.",
        "Cinq tâches : deux pour lundi, trois pour jeudi.",
    ),
    past(
        19,
        15,
        15,
        "Explique ce que fait ce script.",
        "Il copie chaque nuit le dossier Documents sur le disque externe.",
    ),
    past(
        20,
        9,
        38,
        "Quelle est la capitale de l'Australie ?",
        "Canberra.",
    ),
    past(
        21,
        18,
        20,
        "Prépare la liste de courses de la semaine.",
        "Pâtes, riz, poireaux, œufs, lait, pommes et café.",
    ),
    past(
        22,
        12,
        45,
        "Comment s'écrit « rendez-vous » au pluriel ?",
        "Il ne change pas : des rendez-vous.",
    ),
    past(
        24,
        16,
        5,
        "Résume le dernier courriel de Marc.",
        "Marc confirme la livraison pour vendredi.",
    ),
    past(
        27,
        10,
        28,
        "Calcule mon temps de trajet pour Lyon.",
        "Environ deux heures en train depuis Paris.",
    ),
    past(
        31,
        19,
        42,
        "Range les captures d'écran par mois.",
        "Fait : 214 captures rangées dans douze dossiers.",
    ),
    past(
        38,
        14,
        0,
        "Quelle est la date de la prochaine pleine lune ?",
        "Le 24 décembre.",
    ),
];

/// A store holding the demo's conversations.
///
/// # Panics
///
/// Never: the mock store refuses a turn only when told to fail.
#[must_use]
pub fn demo_store() -> MockSessionStore {
    let store = MockSessionStore::new();
    let plugin = PluginId::new("builtin.files");
    for (index, past) in PASTS.iter().enumerate() {
        let session_id = SessionId::new(format!("demo-session-{index:02}"));
        let at =
            DEMO_MIDNIGHT_MS + past.hour * HOUR_MS + past.minute * 60_000 - past.days_ago * DAY_MS;
        let calls: Vec<ToolCall> = past
            .actions
            .iter()
            .enumerate()
            .map(|(n, (summary, decision))| ToolCall {
                id: ToolCallId::new(format!("demo-call-{index:02}-{n}")),
                plugin_id: plugin.clone(),
                tool: "files.read".into(),
                arguments: json!({}),
                decision: Some(*decision),
                summary: Some((*summary).into()),
            })
            .collect();
        let results = calls
            .iter()
            .map(|call| ToolResult {
                call_id: call.id.clone(),
                content: vec![ToolContent::Text { text: "ok".into() }],
                is_error: false,
                undo: None,
            })
            .collect();
        let turn = Turn {
            id: TurnId::new(format!("demo-turn-{index:02}")),
            session_id: session_id.clone(),
            input: UserInput::Text {
                text: past.request.into(),
            },
            lang: Lang::Fr,
            output: past.answer.into(),
            status: past.status,
            tool_calls: calls,
            tool_results: results,
            latency: None,
            started_at_ms: at,
            ended_at_ms: Some(at + 4_000),
        };
        let head = SessionHead {
            id: session_id,
            profile: ModelProfileId::new("standard"),
            created_at_ms: at,
            updated_at_ms: at + 4_000,
        };
        // The mock store fails only when told to.
        if let Err(err) = store.save_turn(&head, &turn) {
            unreachable!("the mock store refused a turn: {err}");
        }
    }
    store
}

/// The answers `store` gives to every page of each search, from the first
/// one to the last (no search, then each of `queries`), to `history.get` of
/// each session listed, and to `profile.list`.
///
/// # Panics
///
/// When `store` refuses a read (a mock told to fail).
#[must_use]
pub fn exchanges(store: &MockSessionStore, queries: &[&str]) -> Vec<Exchange> {
    let limit = page_size();
    let mut exchanges = vec![Exchange {
        command: Command::ProfileList,
        outcome: outcomes::profile_list(),
    }];
    for query in std::iter::once(None).chain(queries.iter().map(|q| Some(*q))) {
        let mut after: Option<HistoryCursor> = None;
        loop {
            let page = store
                .list_sessions(&HistoryQuery {
                    query,
                    after: after.as_ref(),
                    limit,
                })
                .unwrap_or_else(|err| panic!("the demo store cannot list: {err}"));
            let next = page.next.clone();
            exchanges.push(Exchange {
                command: Command::HistoryList {
                    query: query.map(str::to_owned),
                    after: after.take(),
                    limit,
                },
                outcome: CommandOutcome::Sessions {
                    sessions: page.sessions,
                    next: next.clone(),
                },
            });
            match next {
                Some(cursor) => after = Some(cursor),
                None => break,
            }
        }
    }
    for session in store.sessions() {
        exchanges.push(Exchange {
            command: Command::HistoryGet {
                session_id: session.id.clone(),
            },
            outcome: CommandOutcome::Session { session },
        });
    }
    exchanges
}

/// A history the core cannot read: every first page is refused with
/// `history_unavailable`, as the core refuses it when its store fails.
#[must_use]
pub fn unavailable(queries: &[&str]) -> Vec<Exchange> {
    std::iter::once(None)
        .chain(queries.iter().map(|q| Some((*q).to_owned())))
        .map(|query| Exchange {
            command: Command::HistoryList {
                query,
                after: None,
                limit: page_size(),
            },
            outcome: CommandOutcome::Rejected {
                error: CommandError::HistoryUnavailable,
            },
        })
        .collect()
}

/// Every demo history, by fixture name: the demo's conversations, an
/// empty history, and one the core cannot read.
#[must_use]
pub fn all() -> Vec<(&'static str, Exchanges)> {
    let set = |exchanges| Exchanges {
        now_ms: DEMO_NOW_MS,
        exchanges,
    };
    vec![
        ("history", set(exchanges(&demo_store(), &DEMO_QUERIES))),
        (
            "history_empty",
            set(exchanges(&MockSessionStore::new(), &DEMO_QUERIES)),
        ),
        ("history_unavailable", set(unavailable(&DEMO_QUERIES))),
    ]
}

fn page_size() -> PageSize {
    PageSize::new(DEMO_PAGE_SIZE).unwrap_or(PageSize::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_demo_now_is_the_morning_of_7_december_2026_in_paris() {
        // 2026-12-07T00:00:00Z is 1_796_601_600 s (`date -u -d @…`).
        assert_eq!(DEMO_NOW_MS, 1_796_601_600_000 + 9 * HOUR_MS + 15 * 60_000);
        assert_eq!(DEMO_MIDNIGHT_MS, 1_796_601_600_000 - HOUR_MS);
    }

    #[test]
    fn the_demo_history_spans_three_pages_and_every_session_is_read() {
        let sets = all();
        let (_, history) = &sets[0];
        let pages = |query: Option<&str>| {
            history
                .exchanges
                .iter()
                .filter(|e| matches!(&e.command, Command::HistoryList { query: q, .. } if q.as_deref() == query))
                .count()
        };
        assert_eq!(pages(None), 3);
        assert_eq!(pages(Some("xyz")), 1);
        let gets = history
            .exchanges
            .iter()
            .filter(|e| matches!(e.command, Command::HistoryGet { .. }))
            .count();
        assert_eq!(gets, PASTS.len());
    }

    #[test]
    fn a_search_for_build_finds_only_the_requests_that_name_it() {
        let store = demo_store();
        let page = store
            .list_sessions(&HistoryQuery {
                query: Some("build"),
                ..HistoryQuery::default()
            })
            .unwrap();
        assert_eq!(page.sessions.len(), 4);
        assert!(
            page.sessions
                .iter()
                .all(|s| s.preview.to_lowercase().contains("build"))
        );
        assert_eq!(page.sessions[0].id, SessionId::new("demo-session-00"));
    }

    /// Writes each demo history as a JSON fixture for the HUD
    /// (`TS_RS_EXPORT_DIR/fixtures/exchanges`).
    #[test]
    fn export_exchanges() {
        let Some(dir) = std::env::var_os("TS_RS_EXPORT_DIR") else {
            return;
        };
        let dir = std::path::Path::new(&dir).join("fixtures/exchanges");
        std::fs::create_dir_all(&dir).unwrap();
        for (name, set) in all() {
            let json = serde_json::to_string_pretty(&set).unwrap();
            std::fs::write(dir.join(format!("{name}.json")), json + "\n").unwrap();
        }
    }
}
