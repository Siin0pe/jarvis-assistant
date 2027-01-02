//! The mock embedder: a text's vector counts the words it holds.

use async_trait::async_trait;
use parking_lot::Mutex;

use crate::embedding::Embedding;
use crate::traits::TextEmbedder;

/// An embedder that knows `words`: a text's vector has one value per word, 1
/// when the text holds it, and a last value so that no text is without one.
#[derive(Debug, Default)]
pub struct MockTextEmbedder {
    words: Vec<String>,
    asked: Mutex<Vec<String>>,
    silent: bool,
}

impl MockTextEmbedder {
    /// An embedder that tells texts apart by `words`.
    #[must_use]
    pub fn new(words: &[&str]) -> Self {
        Self {
            words: words.iter().map(|word| (*word).to_owned()).collect(),
            ..Self::default()
        }
    }

    /// An embedder that is not ready: it never gives a vector.
    #[must_use]
    pub fn silent() -> Self {
        Self {
            silent: true,
            ..Self::default()
        }
    }

    /// Every text asked so far, in order.
    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().clone()
    }
}

#[async_trait]
impl TextEmbedder for MockTextEmbedder {
    async fn embed(&self, texts: &[String]) -> Option<Vec<Embedding>> {
        self.asked.lock().extend(texts.iter().cloned());
        if self.silent {
            return None;
        }
        texts
            .iter()
            .map(|text| {
                let mut values: Vec<f32> = self
                    .words
                    .iter()
                    .map(|word| f32::from(u8::from(text.contains(word.as_str()))))
                    .collect();
                values.push(0.1);
                Embedding::new(values)
            })
            .collect()
    }
}
