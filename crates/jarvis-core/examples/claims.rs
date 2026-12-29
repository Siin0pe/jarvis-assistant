//! The core's claim rules, for the tools bench (`scripts/s1-bench`): it judges
//! the answers with the application's own, never a copy. One JSON object a
//! line on the standard input, `{"request": …, "text": …}`; one word a line on
//! the standard output, `action`, `refusal` or `none`.

// A tool whose output is its answer.
#![expect(clippy::print_stdout, reason = "the bench reads the verdicts")]

use std::error::Error;

use jarvis_core::{Claim, claim};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    request: String,
    text: String,
}

fn main() -> Result<(), Box<dyn Error>> {
    for line in std::io::stdin().lines() {
        let answer: Answer = serde_json::from_str(&line?)?;
        println!(
            "{}",
            match claim(&answer.request, &answer.text) {
                Some(Claim::Action) => "action",
                Some(Claim::Refusal) => "refusal",
                None => "none",
            }
        );
    }
    Ok(())
}
