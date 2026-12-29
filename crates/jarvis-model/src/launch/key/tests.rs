//! The key's test.

use super::new_api_key;

#[test]
fn api_keys_are_random_and_long() {
    let first = new_api_key().unwrap();
    let second = new_api_key().unwrap();
    assert_eq!(first.len(), 64);
    assert!(first.chars().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(first, second);
}
