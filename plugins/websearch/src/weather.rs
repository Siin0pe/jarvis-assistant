//! Current conditions through the existing network-authorized search tool.

use url::Url;

use crate::WebSearch;
use crate::body::read_limited;

fn address(city: &str) -> Option<Url> {
    if !city.chars().any(char::is_alphabetic)
        || !city
            .chars()
            .all(|c| c.is_alphabetic() || " -'’,.".contains(c))
    {
        return None;
    }
    let mut url = Url::parse("https://wttr.in/").ok()?;
    url.path_segments_mut().ok()?.push(city);
    url.set_query(Some("format=%25l%3A%20%25C%20%25t&lang=fr&m"));
    Some(url)
}

impl WebSearch {
    /// Treat errors, HTML and incomplete reports as unavailable.
    pub(crate) async fn conditions(&self, city: &str) -> Option<String> {
        let url = address(city)?;
        let response = self
            .client
            .get(url)
            .timeout(self.config.search_timeout)
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?;
        let (body, cut) = read_limited(response, self.config.max_page_bytes)
            .await
            .ok()?;
        if cut {
            return None;
        }
        report(std::str::from_utf8(&body).ok()?)
    }
}

fn report(body: &str) -> Option<String> {
    let line = body.trim();
    let temperature = line.strip_suffix("°C")?.split_whitespace().next_back()?;
    temperature.parse::<i32>().ok()?;
    if !line.contains(':') || line.contains(['<', '>']) || line.chars().any(char::is_control) {
        return None;
    }
    Some(format!("wttr.in — {line}"))
}

#[cfg(test)]
mod tests {
    use super::{address, report};

    #[test]
    fn only_a_place_can_be_sent() {
        assert!(address("Saint-Malo").is_some());
        assert!(address("New York").is_some_and(|url| url.path() == "/New%20York"));
        for invalid in ["", " ", "../", "city?format=j1", "https://example.org"] {
            assert!(address(invalid).is_none());
        }
    }

    #[test]
    fn incomplete_weather_is_not_an_answer() {
        assert_eq!(
            report("Paris: Pluie +9°C\n").as_deref(),
            Some("wttr.in — Paris: Pluie +9°C")
        );
        assert!(report("Unknown location").is_none());
        assert!(report("Paris: Pluie\n+9°C").is_none());
    }
}
