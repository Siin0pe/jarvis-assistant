//! The base URL's rule, tested alone: no profile, no disk.

use super::{ProfileError, local_port};

#[test]
fn a_plain_local_url_gives_its_port() {
    assert_eq!(local_port("http://127.0.0.1:8080"), Ok(8080));
    assert_eq!(local_port("http://127.0.0.1:8080/"), Ok(8080));
    assert_eq!(local_port("http://127.0.0.1:1"), Ok(1));
    assert_eq!(local_port("http://127.0.0.1:65535"), Ok(65535));
}

#[test]
fn a_url_that_is_not_plain_http_on_localhost_is_refused() {
    for url in [
        "http://0.0.0.0:8080",
        "http://localhost:8080",
        "http://192.168.1.2:8080",
        "https://127.0.0.1:8080",
        "http://127.0.0.1",
        "http://127.0.0.1:0",
        "http://127.0.0.1:8080/v1",
        "http://user@127.0.0.1:8080",
        "http://:secret@127.0.0.1:8080",
        "http://127.0.0.1:8080?x=1",
        "http://127.0.0.1:8080#x",
        "not a url",
    ] {
        assert!(
            matches!(local_port(url), Err(ProfileError::BadBaseUrl(_))),
            "{url} accepted"
        );
    }
}
