//! Requests for a figure that changes (weather, prices, rates): the model
//! must call a tool before it answers (JAR-507).
//!
//! Asked « combien font 100 euros en dollars ? » in the middle of a
//! conversation, the model answered « 108,55, au taux actuel » from memory,
//! with the tool that knows at hand. A tool's description makes it rarer,
//! never impossible; a required call does.

use super::claims::words::{normalize, starts_a_word};

/// Words that ask for such a figure, lowercase, matched from the start of a
/// word. A request matched by mistake costs one useless call, a missed one a
/// figure from memory.
const LIVE: &[&str] = &[
    // Weather and air.
    "météo",
    "quel temps fait",
    "quel temps il ",
    "quel temps fera",
    "pleuvoir",
    "pleut",
    "neiger",
    "qualité de l'air",
    "pollué",
    "weather",
    "going to rain",
    "will it rain",
    "air quality",
    // Money.
    "taux de change",
    "exchange rate",
    "bitcoin",
    "ethereum",
    "crypto",
    "cours de l'",
    "cours du ",
    "l'action ",
    "stock price",
    "euros en ",
    "dollars en ",
    "livres sterling",
    "euros in ",
    "dollars in ",
    // Prices at the pump.
    "gazole",
    "sp95",
    "prix de l'essence",
    // Dates that move.
    "jour férié",
    "jours fériés",
    "public holiday",
    "prochain épisode",
    "next episode",
    // The rest.
    "nutriscore",
    "nutri-score",
    "séisme",
    "tremblement de terre",
    "earthquake",
];

/// Uses of these words that ask for no figure.
const NOT_LIVE: &[&str] = &["au cours d", "en cours d"];

/// Whether `request` asks for a figure the model cannot know.
pub(super) fn asks_live_figure(request: &str) -> bool {
    let mut request = normalize(request);
    for other in NOT_LIVE {
        request = request.replace(other, "");
    }
    LIVE.iter().any(|words| {
        request
            .match_indices(words)
            .any(|(at, _)| starts_a_word(&request, at))
    })
}

#[cfg(test)]
mod tests {
    use super::asks_live_figure;

    #[test]
    fn a_figure_that_changes_is_live() {
        for request in [
            "Il va pleuvoir demain à Lille ?",
            "Quel temps fait-il ?",
            "Combien font 100 euros en dollars ?",
            "L’action Apple est à combien ?",
            "Quel est le cours de l'or ?",
            "Le Nutella a quel Nutri-Score ?",
            "Will it rain tomorrow?",
        ] {
            assert!(asks_live_figure(request), "{request}");
        }
    }

    #[test]
    fn other_requests_are_free() {
        for request in [
            "Quelle est la capitale du Pérou ?",
            "Résume ce qui s'est dit au cours du dîner",
            "Où en est le téléchargement en cours de route ?",
            "Combien de temps pour cuire un œuf ?",
            "Quel temps de trajet jusqu'à Lyon ?",
            "Raconte-moi une blague",
        ] {
            assert!(!asks_live_figure(request), "{request}");
        }
    }
}
