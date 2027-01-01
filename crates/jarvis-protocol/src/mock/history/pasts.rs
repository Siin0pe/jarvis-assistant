//! The demo history's conversations: when each happened, what was
//! asked, what was done and answered.

use crate::permission::Decision;
use crate::turn::TurnStatus;

/// A past conversation of the demo: when, what was asked, what was done.
pub(super) struct Past {
    pub(super) days_ago: u64,
    pub(super) hour: u64,
    pub(super) minute: u64,
    pub(super) request: &'static str,
    pub(super) actions: &'static [(&'static str, Decision)],
    pub(super) answer: &'static str,
    pub(super) status: TurnStatus,
    /// A second request of the same conversation, and its answer.
    pub(super) follow_up: Option<(&'static str, &'static str)>,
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
        follow_up: None,
    }
}

/// The demo's conversations, newest first, as the mockup's
/// `Historique.dc.html` begins.
pub(super) const PASTS: &[Past] = &[
    Past {
        follow_up: Some((
            "Détaille les erreurs du build",
            "Voici les erreurs du build :\n\n- test_db_connect : délai dépassé après 5 secondes.\n- test_db_pool : même délai, sur la deuxième connexion.\n\nLes deux viennent de db.connect, qui attend la base sans relancer. La base démarre en 8 secondes sur le runner, plus que le délai des tests. Je propose de passer le délai à 20 secondes et de relancer la suite.\n\nRien d'autre ne change entre les exécutions : même commit, même image, mêmes variables. Le premier test échoue toujours, le second seulement quand le premier a pris toute la réserve de connexions.",
        )),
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
            "Le dernier build a échoué sur deux tests, tous deux sur le délai de connexion à la base. Relancés avec 20 secondes de délai, ils passent.",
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
