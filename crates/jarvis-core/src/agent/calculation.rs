//! Requests for a calculation: a figure the model gives with no call was
//! counted in its head, and it is asked again once (JAR-567,
//! `run/retry.rs`).
//!
//! Its second answer stands even with no call: a sum is right more often
//! than not, unlike a price from memory (`live.rs`). No tool is looked for:
//! asked again with the calculator off, the model only thinks a moment more.

use super::claims::words::{normalize, starts_a_word};

/// Words of a calculation, lowercase, matched from the start of a word. The
/// answer waits for its end when one matches: no word of a request that asks
/// for a long text.
const CALCULATION: &[&str] = &[
    "combien font",
    "calcule",
    "divisé par",
    "multiplié par",
    "racine carrée",
    "sinus de",
    "cosinus",
    "tangente",
    "logarithme",
    "factorielle",
    "how much is",
    "divided by",
    "multiplied by",
    "square root",
    "sine of",
    "cosine",
    "logarithm",
    "factorial",
];

/// Words that ask for an amount: a calculation when the request has a number.
const AMOUNT: &[&str] = &[
    "combien",
    "quelle vitesse",
    "quelle heure",
    "quelle durée",
    "la moyenne",
    "convertis",
    "pour cent",
    "how much",
    "how many",
    "how long",
    "how fast",
    "what time",
    "the average",
    "convert",
    "percent",
];

/// Signs written only to calculate, between or after numbers.
const SIGNS: [char; 6] = ['+', '*', '×', '÷', '^', '%'];

/// Whether `request` asks for a calculation.
pub(super) fn asks_calculation(request: &str) -> bool {
    let request = normalize(request);
    let has = |words: &[&str]| {
        words.iter().any(|word| {
            request
                .match_indices(word)
                .any(|(at, _)| starts_a_word(&request, at))
        })
    };
    let number = request.contains(|c: char| c.is_ascii_digit());
    has(CALCULATION) || (number && (has(AMOUNT) || request.contains(SIGNS)))
}

#[cfg(test)]
mod tests {
    use super::asks_calculation;

    #[test]
    fn a_calculation_is_told_by_its_words_or_its_signs() {
        for request in [
            "Combien font deux cent cinquante divisé par huit ?",
            "Quel est le sinus de 30 degrés ?",
            "17,5 % de 2349",
            "12 × 7",
            "J'ai dormi de 23h40 à 7h15, ça fait combien d'heures ?",
            "437 km en 5 heures, ça fait quelle vitesse ?",
            "Convertis 26 miles en km",
            "What is the square root of two?",
            "How long is it from 23:40 to 7:15?",
        ] {
            assert!(asks_calculation(request), "{request}");
        }
    }

    #[test]
    fn other_requests_stream_as_they_come() {
        for request in [
            "Raconte-moi 3 blagues",
            "Donne-moi deux idées de film",
            "Un livre en anglais sur la mer ?",
            "Qui a gagné la coupe du monde en 1998 ?",
            "Écris un texte de 200 mots sur la mer",
            "Combien de temps pour cuire un œuf ?",
            "J'ai une sinusite, que faire ?",
            "Rappelle-moi d'appeler Paul à 15h",
            "Résume la guerre de 14-18",
        ] {
            assert!(!asks_calculation(request), "{request}");
        }
    }
}
