//! The services Jarvis knows of (ADR-0238, ADR-0236): the official registry
//! services whose domain Jarvis checks.

use jarvis_protocol::KnownServices;

mod official;

/// The catalogue servers and official registry services Jarvis knows
/// (ADR-0238). The catalogue has no server today; a connection the user adds
/// stays a server outside the catalogue.
#[must_use]
pub fn known_services() -> KnownServices {
    KnownServices {
        servers: Vec::new(),
        official: official::SERVICES.to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_catalogue_server_remains() {
        let known = known_services();
        assert!(known.entries().next().is_none());
    }

    #[test]
    fn the_protocols_mock_offers_the_same_official_services() {
        let adapter = known_services();
        let mock = jarvis_protocol::mock::known_services();
        for line in &mock.official {
            assert!(adapter.official.contains(line), "{}", line.entry);
        }
    }
}
