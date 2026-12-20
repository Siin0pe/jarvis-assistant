//! Prefer an explicit French spelling to a guessed first name.

pub(super) fn spelled_name(lower: &str) -> Option<String> {
    let (prefix, tail) = lower
        .rsplit_once("prénom ")
        .or_else(|| lower.rsplit_once("prenom "))?;
    let mut parts = tail
        .split(|c: char| !c.is_alphabetic())
        .filter(|s| !s.is_empty())
        .peekable();
    let name = parts.next()?;
    let mut spelling = String::new();
    while let Some(word) = parts.next() {
        let letter = match word {
            "elle" | "aile" => 'l',
            "emme" | "aime" => 'm',
            "enne" | "haine" => 'n',
            "air" => 'r',
            "i" if parts.next_if_eq(&"grec").is_some() => 'y',
            _ if word.len() == 1 => word.chars().next()?,
            _ => return None,
        };
        spelling.push(letter);
    }
    if spelling.len() < 2 || spelling.get(..1) != name.get(..1) {
        return None;
    }
    let mut letters = spelling.chars();
    let first = letters.next()?.to_ascii_uppercase();
    Some(format!("{prefix}prénom {first}{}", letters.as_str()))
}

#[cfg(test)]
mod tests {
    use super::spelled_name;

    #[test]
    fn only_a_spelled_suffix_replaces_the_name() {
        assert_eq!(
            spelled_name("que signifie le prénom lila, elle y l a ?").as_deref(),
            Some("que signifie le prénom Lyla")
        );
        assert_eq!(
            spelled_name("le prénom lou, l o u").as_deref(),
            Some("le prénom Lou")
        );
        assert_eq!(spelled_name("le prénom lou, elle a quel âge ?"), None);
        assert_eq!(spelled_name("Elle y va"), None);
    }
}
