//! The tools closest in meaning to the request, so that the ones that wait
//! for `tools.load` and answer it are in the request from the start
//! (ADR-0236). The model still decides: nothing is called, and nothing it was
//! offered is taken away.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use jarvis_protocol::{Embedding, TextEmbedder, ToolSpec};
use parking_lot::Mutex;

/// How many of the closest tools are kept, those the model already has
/// included (measure: `docs/architecture/core.md`).
const CLOSEST: usize = 16;

/// Tools are added only when one of this many closest waits: any change in
/// the tools makes the model read its whole context again, which a request the
/// tools at hand answer must not pay (measure: `docs/architecture/core.md`).
pub(super) const DECISIVE: usize = 2;

/// The longest text of a request or of a tool compared, in characters: the
/// model reads 512 tokens, and a character takes one at most.
const LONGEST: usize = 400;

/// The longest first sentence of a tool's description compared, in characters.
const LONGEST_SENTENCE: usize = 300;

/// How many tools are read at once (proposed).
const BATCH: usize = 16;

/// The longest the turn waits for the search (proposed; measure:
/// `docs/architecture/core.md`).
const LIMIT: Duration = Duration::from_secs(3);

/// Finds the closest tools with an embedder.
pub(crate) struct ClosestTools {
    embedder: Arc<dyn TextEmbedder>,
    /// What each tool's text means, kept from one turn to the next; never
    /// held across a wait.
    known: Mutex<HashMap<String, Arc<Embedding>>>,
}

impl ClosestTools {
    pub(crate) fn new(embedder: Arc<dyn TextEmbedder>) -> Self {
        Self {
            embedder,
            known: Mutex::default(),
        }
    }

    /// The names of the tools closest to `request`, the closest first; none
    /// when the embedder is not ready. Without `previous`, the request before
    /// it, « et demain ? » says nothing of its subject; yet a request that
    /// changes subject must not be read through it. So each reading ranks the
    /// tools, and the two rankings take turns.
    pub(super) async fn of<'a>(
        &self,
        tools: &[&'a ToolSpec],
        request: &str,
        previous: Option<&str>,
    ) -> Vec<&'a str> {
        let mut readings = vec![excerpt(request, LONGEST)];
        if let Some(previous) = previous {
            let half = LONGEST / 2;
            readings.push(format!(
                "{} {}",
                excerpt(previous, half),
                excerpt(request, half)
            ));
        }
        let texts: Vec<String> = tools.iter().map(|tool| tool_text(tool)).collect();
        let search = tokio::time::timeout(LIMIT, self.meanings(&readings, &texts)).await;
        let Ok(Some((readings, meanings))) = search else {
            return Vec::new();
        };
        let rankings: Vec<Vec<usize>> = readings
            .iter()
            .map(|reading| ranked(reading, &meanings))
            .collect();
        in_turns(&rankings)
            .into_iter()
            .take(CLOSEST)
            .filter_map(|n| tools.get(n).map(|tool| tool.name.as_str()))
            .collect()
    }

    /// What `readings` and the tools' `texts` mean. Only the tools not known
    /// yet are asked, a few at a time and each kept as it comes: a search cut
    /// by [`LIMIT`] on a slow machine goes on at the next request. The tools
    /// gone are forgotten.
    async fn meanings(
        &self,
        readings: &[String],
        texts: &[String],
    ) -> Option<(Vec<Embedding>, Vec<Arc<Embedding>>)> {
        let unknown: Vec<String> = {
            let mut known = self.known.lock();
            known.retain(|text, _| texts.contains(text));
            texts
                .iter()
                .filter(|text| !known.contains_key(*text))
                .cloned()
                .collect()
        };
        for batch in unknown.chunks(BATCH) {
            let meanings = self.embedder.embed(batch).await?;
            self.known.lock().extend(
                batch
                    .iter()
                    .cloned()
                    .zip(meanings.into_iter().map(Arc::new)),
            );
        }
        let readings = self.embedder.embed(readings).await?;
        let known = self.known.lock();
        let tools: Option<_> = texts.iter().map(|text| known.get(text).cloned()).collect();
        Some((readings, tools?))
    }
}

/// What is compared of a tool: its name in words and the first sentence of
/// its description, the line the index of `tools.load` holds too.
fn tool_text(tool: &ToolSpec) -> String {
    let description = tool.description.trim();
    let sentence = description
        .split_once(". ")
        .map_or(description, |(first, _)| first);
    let sentence: String = sentence.chars().take(LONGEST_SENTENCE).collect();
    format!("{}. {sentence}", tool.name.replace(['.', '_'], " "))
}

/// `text`, or its start and its end when it is longer than `longest`
/// characters: what is asked stands before or after a pasted text.
fn excerpt(text: &str, longest: usize) -> String {
    let count = text.chars().count();
    if count <= longest {
        return text.to_owned();
    }
    let half = longest / 2;
    text.chars()
        .take(half)
        .chain(text.chars().skip(count - half))
        .collect()
}

/// The places of `tools` in the order of their closeness to `reading`; equal
/// ones keep theirs.
fn ranked(reading: &Embedding, tools: &[Arc<Embedding>]) -> Vec<usize> {
    let closeness: Vec<f32> = tools.iter().map(|tool| reading.closeness(tool)).collect();
    let mut places: Vec<usize> = (0..tools.len()).collect();
    places.sort_by(|&a, &b| closeness[b].total_cmp(&closeness[a]));
    places
}

/// The first of each ranking, then the second of each, each place once.
fn in_turns(rankings: &[Vec<usize>]) -> Vec<usize> {
    let longest = rankings.iter().map(Vec::len).max().unwrap_or_default();
    let mut places = Vec::with_capacity(longest);
    for n in 0..longest {
        for place in rankings.iter().filter_map(|ranking| ranking.get(n)) {
            if !places.contains(place) {
                places.push(*place);
            }
        }
    }
    places
}

#[cfg(test)]
mod tests;
