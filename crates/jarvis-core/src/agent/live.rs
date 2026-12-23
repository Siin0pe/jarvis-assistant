//! Requests for a figure that changes (weather, prices, rates): never
//! answered from memory (JAR-507).
//!
//! Asked « combien font 100 euros en dollars ? » in the middle of a
//! conversation, the model answered « 108,55, au taux actuel » from memory,
//! with the tool that knows at hand. A short thinking before the first step
//! makes it call the tool, and an answer that still gives a figure with no
//! call is replaced by an honest notice (`run/retry.rs`).
//!
//! Requiring a call of the server (`tool_choice`) is no way to do it:
//! Qwen3.5-9B then writes its figure from memory first, and as it may not
//! end without a call, it went on for 9,000 tokens. It also could not ask
//! « dans quelle ville ? ».

use super::claims::words::{normalize, starts_a_word};

/// Words that ask for such a figure, lowercase, matched from the start of a
/// word. A request matched by mistake costs a short thinking, a missed one
/// may get a figure from memory.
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
    "fait beau",
    "fera beau",
    "froid dehors",
    "chaud dehors",
    "température dehors",
    "température extérieure",
    "un parapluie",
    "an umbrella",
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
    "fait combien d'euros",
    "fait combien de dollars",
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

/// Money, whose worth moves: with a word of [`WORTH`], such a figure is asked.
const MONEY: &[&str] = &[
    "dollar",
    "euro ",
    "euros",
    "livre sterling",
    "yen",
    "franc suisse",
    "ether",
    "pound sterling",
];

/// Words that ask what something is worth.
const WORTH: &[&str] = &["vaut", "valent", "à combien", "worth"];

/// Uses of these words that ask for no figure.
const NOT_LIVE: &[&str] = &["au cours d", "en cours d"];

/// Whether `request` asks for a figure the model cannot know.
pub(super) fn asks_live_figure(request: &str) -> bool {
    let mut request = normalize(request);
    for other in NOT_LIVE {
        request = request.replace(other, "");
    }
    let has = |words: &[&str]| {
        words.iter().any(|word| {
            request
                .match_indices(word)
                .any(|(at, _)| starts_a_word(&request, at))
        })
    };
    has(LIVE) || (has(MONEY) && has(WORTH))
}

/// Whether `answer` gives a figure.
pub(super) fn gives_figure(answer: &str) -> bool {
    answer.contains(char::is_numeric)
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
            "Le dollar vaut combien ?",
            "Combien vaut un ether ?",
            "L'euro est à combien ?",
            "How much is a dollar worth?",
            "Une livre, ça fait combien d'euros ?",
            "Je prends un parapluie demain ?",
            "Il fait froid dehors à Strasbourg ?",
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
            "Une livre vaut combien de grammes ?",
            "Ça vaut le coup d'apprendre Rust ?",
            "J'ai dépensé 12 euros et 8 euros, ça fait combien ?",
            "Quand a été créé l'euro ?",
        ] {
            assert!(!asks_live_figure(request), "{request}");
        }
    }
}
