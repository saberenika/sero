//! AI vocabulary matcher: the benchmark word list (`engine/data/ai_vocab.json`, word -> document-frequency
//! ratio) behind an Aho-Corasick automaton, matched case-insensitively on whole word tokens.
//! The token rule is the Python one: `[A-Za-z][A-Za-z\-]+`, compared in lower case against the list.

use std::collections::HashMap;
use std::path::Path;

use aho_corasick::AhoCorasick;
use serde::{Deserialize, Serialize};

use crate::error::EngineError;

/// One matched vocabulary word with its count, ratio and offsets (char indices, at most 20).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct VocabHit {
    /// Lowercase word.
    pub word: String,
    /// Number of occurrences in the text.
    pub count: usize,
    /// Document-frequency ratio from the benchmark.
    pub ratio: f64,
    /// `[start, end]` char offsets, first 20 occurrences.
    pub offsets: Vec<[usize; 2]>,
}

/// The loaded list and its automaton.
#[derive(Debug, Clone)]
pub struct AiVocab {
    ratios: HashMap<String, f64>,
    automaton: Option<AhoCorasick>,
}

#[derive(Debug, Deserialize)]
struct VocabFile {
    #[serde(default)]
    words: HashMap<String, f64>,
}

impl AiVocab {
    /// Build from a `word -> ratio` map. Empty words are dropped; keys are lowercased.
    #[must_use]
    pub fn from_words(words: &HashMap<String, f64>) -> Self {
        let mut ratios = HashMap::new();
        for (word, ratio) in words {
            let key = word.trim().to_lowercase();
            if !key.is_empty() {
                ratios.insert(key, *ratio);
            }
        }
        let patterns: Vec<&str> = ratios.keys().map(String::as_str).collect();
        let automaton = if patterns.is_empty() {
            None
        } else {
            AhoCorasick::builder().ascii_case_insensitive(true).build(&patterns).ok()
        };
        Self { ratios, automaton }
    }

    /// Load `ai_vocab.json`.
    ///
    /// # Errors
    /// Returns 500 `internal_error` when the file is missing or not the expected JSON.
    pub fn load(path: &Path) -> Result<Self, EngineError> {
        let raw = std::fs::read_to_string(path).map_err(|e| EngineError::internal(format!("ai_vocab: {e}")))?;
        let file: VocabFile = serde_json::from_str(&raw).map_err(|e| EngineError::internal(format!("ai_vocab JSON: {e}")))?;
        Ok(Self::from_words(&file.words))
    }

    /// Number of known AI-vocabulary words.
    #[must_use]
    pub fn len(&self) -> usize {
        self.ratios.len()
    }

    /// Whether the list is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ratios.is_empty()
    }

    /// The ratio of a word, when it is in the list.
    #[must_use]
    pub fn ratio(&self, word: &str) -> Option<f64> {
        self.ratios.get(&word.to_lowercase()).copied()
    }

    /// True when the word (lowercased) is in the list, through the Aho-Corasick automaton.
    #[must_use]
    pub fn matches_word(&self, word: &str) -> bool {
        let lower = word.to_lowercase();
        self.automaton.as_ref().is_some_and(|ac| ac.is_match(&lower) && self.ratios.contains_key(&lower))
    }

    /// Hits in `text`, sorted by count (desc) then ratio (desc), at most `limit`.
    #[must_use]
    pub fn hits(&self, text: &str, limit: usize) -> Vec<VocabHit> {
        if self.ratios.is_empty() {
            return Vec::new();
        }
        let mut acc: HashMap<String, VocabHit> = HashMap::new();
        let mut order: Vec<String> = Vec::new();
        for (token, start, end) in vocabulary_tokens(text) {
            let lower = token.to_lowercase();
            if !self.matches_word(&lower) {
                continue;
            }
            let Some(ratio) = self.ratios.get(&lower).copied() else {
                continue;
            };
            let hit = acc.entry(lower.clone()).or_insert_with(|| {
                order.push(lower.clone());
                VocabHit { word: lower, count: 0, ratio, offsets: Vec::new() }
            });
            hit.count += 1;
            if hit.offsets.len() < 20 {
                hit.offsets.push([start, end]);
            }
        }
        let mut hits: Vec<VocabHit> = order.into_iter().filter_map(|w| acc.remove(&w)).collect();
        hits.sort_by(|a, b| b.count.cmp(&a.count).then(b.ratio.total_cmp(&a.ratio)));
        hits.truncate(limit);
        hits
    }
}

/// Tokens matching `[A-Za-z][A-Za-z\-]+` with char offsets `(token, start, end)`. The first char is an
/// ASCII letter and there is at least one more char from `[A-Za-z-]`.
#[must_use]
pub fn vocabulary_tokens(text: &str) -> Vec<(String, usize, usize)> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0_usize;
    while i < chars.len() {
        let Some(&c) = chars.get(i) else { break };
        if !c.is_ascii_alphabetic() {
            i += 1;
            continue;
        }
        let start = i;
        let mut j = i + 1;
        while let Some(&n) = chars.get(j) {
            if n.is_ascii_alphabetic() || n == '-' {
                j += 1;
            } else {
                break;
            }
        }
        if j > start + 1 {
            let token: String = chars.get(start..j).map_or_else(String::new, |s| s.iter().collect());
            out.push((token, start, j));
            i = j;
        } else {
            i = start + 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vocab() -> AiVocab {
        AiVocab::from_words(&HashMap::from([
            ("robust".to_owned(), 6.8),
            ("leverage".to_owned(), 4.0),
            ("foster".to_owned(), 2.0),
            ("well-known".to_owned(), 1.0),
        ]))
    }

    #[test]
    fn matches_whole_words_case_insensitively() {
        let v = vocab();
        assert!(v.matches_word("Robust"));
        assert!(v.matches_word("robust"));
        assert!(!v.matches_word("robustly"));
        assert!(!v.matches_word("unrobust"));
    }

    #[test]
    fn hits_count_and_track_offsets() {
        let v = vocab();
        let text = "A robust plan. Robust and robust, no robustness. Leverage the well-known idea.";
        let hits = v.hits(text, 50);
        let robust = hits.iter().find(|h| h.word == "robust").expect("robust hit");
        assert_eq!(robust.count, 3);
        assert_eq!(robust.offsets.first(), Some(&[2, 8]));
        // robustness is a different word and is not counted
        assert!(hits.iter().all(|h| h.word != "robustness"));
        let hyphen = hits.iter().find(|h| h.word == "well-known").expect("hyphen hit");
        assert_eq!(hyphen.count, 1);
    }

    #[test]
    fn hits_sorted_by_count_then_ratio_and_limited() {
        let v = vocab();
        let hits = v.hits("leverage robust robust foster", 2);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits.first().map(|h| h.word.as_str()), Some("robust"));
        assert_eq!(hits.get(1).map(|h| h.word.as_str()), Some("leverage"));
    }

    #[test]
    fn offsets_are_char_indices_not_bytes() {
        let v = vocab();
        let hits = v.hits("é robust", 5);
        assert_eq!(hits.first().and_then(|h| h.offsets.first()), Some(&[2, 8]));
    }

    #[test]
    fn real_vocab_file_loads() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../engine/data/ai_vocab.json");
        let v = AiVocab::load(&path).expect("vocab file");
        assert_eq!(v.len(), 154);
        assert!(v.ratio("robust").is_some());
    }
}
