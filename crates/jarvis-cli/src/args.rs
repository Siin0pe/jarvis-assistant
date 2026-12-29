//! The command line of EF-16: the arguments [`clap`] reads, and the request
//! they make.

use clap::{Parser, Subcommand};

/// Ask Jarvis, or show what it is doing, from the terminal.
#[derive(Debug, Parser)]
#[command(name = "jarvis", version, about)]
pub(crate) struct Cli {
    /// What to do.
    #[command(subcommand)]
    pub(crate) action: Action,
}

/// The commands of EF-16.
#[derive(Debug, Subcommand)]
pub(crate) enum Action {
    /// Show Jarvis's state.
    Status,
    /// Ask Jarvis and print its answer as it streams.
    Ask {
        /// The request, as typed. Quote it if it has spaces.
        #[arg(required = true, num_args = 1..)]
        text: Vec<String>,
    },
    /// Stop listening and keep the conversation.
    Pause,
    /// Stop listening and close the conversation.
    Stop,
}

/// Reads the arguments of the command line.
pub(crate) fn parse() -> Cli {
    Cli::parse()
}

/// The request of `ask`: the words typed, joined into one line.
pub(crate) fn ask_text(words: &[String]) -> String {
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use super::ask_text;

    #[test]
    fn the_words_of_a_request_are_joined_with_one_space() {
        let words = ["Jarvis", "dis-moi", "l'heure"].map(str::to_owned);
        assert_eq!(ask_text(&words), "Jarvis dis-moi l'heure");
    }
}
