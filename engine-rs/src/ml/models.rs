//! The fitted logistic models in `engine/data/sentence_model.json` (sentence probability and the
//! mixed-document probability) plus the combiner (`combiner.json`): boosted trees over the Vanguard
//! logit and 9 writing-style counts. Ports `calibration.linear`, `detect.mixed_features` and
//! `combiner.py`.

use std::collections::{HashMap, HashSet};

use serde::Deserialize;
use serde_json::Value;

use super::calibration::{LinearModel, interp, logit};

/// Feature names of the combiner, in tree order (must match `combiner.json`).
pub const COMBINER_FEATURES: [&str; 10] = [
    "vanguard_logit",
    "sent_len_mean",
    "sent_len_sd",
    "word_len_mean",
    "type_token",
    "comma_rate",
    "long_word_share",
    "contraction_rate",
    "first_person_rate",
    "stopword_share",
];

const STOPWORDS: [&str; 47] = [
    "the", "a", "an", "and", "or", "but", "of", "to", "in", "on", "at", "for", "with", "by", "from", "as",
    "is", "are", "was", "were", "be", "been", "it", "this", "that", "these", "those", "he", "she", "they",
    "we", "you", "i", "not", "no", "so", "if", "then", "than", "there", "here", "which", "who", "what",
    "when", "where", "how",
];

/// `[A-Za-z']+` tokens, in order (hand-scanned: no regex cache, no panics).
#[must_use]
pub fn word_tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        if ch.is_ascii_alphabetic() || ch == '\'' {
            cur.push(ch);
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Split on `[.!?]+\s+` the same way as the Python `_SENT` pattern.
#[must_use]
pub fn sentence_chunks(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut start = 0_usize;
    let mut i = 0_usize;
    while i < chars.len() {
        if matches!(chars.get(i), Some('.' | '!' | '?')) {
            let mut j = i;
            while matches!(chars.get(j), Some('.' | '!' | '?')) {
                j += 1;
            }
            let mut k = j;
            while matches!(chars.get(k), Some(c) if c.is_whitespace()) {
                k += 1;
            }
            if k > j {
                let seg: String = chars.get(start..i).map_or_else(String::new, |s| s.iter().collect());
                out.push(seg);
                start = k;
                i = k;
                continue;
            }
            i = j;
            continue;
        }
        i += 1;
    }
    if start < chars.len() {
        let seg: String = chars.get(start..).map_or_else(String::new, |s| s.iter().collect());
        out.push(seg);
    }
    out
}

/// The sentence model (ctx/para/doc -> P sentence is AI) and its mixed model.
#[derive(Debug, Clone, Deserialize)]
pub struct SentenceModel {
    /// The logistic sentence model.
    pub sentence: LinearModel,
    /// The logistic mixed-document model.
    pub mixed: LinearModel,
    /// Optional `method` (`k`, `clip_paragraph`).
    #[serde(default)]
    pub method: Value,
}

impl SentenceModel {
    /// Highlight threshold (default 0.5).
    #[must_use]
    pub fn highlight(&self) -> f64 {
        self.sentence.highlight.unwrap_or(0.5)
    }
}

/// Count `words` that are in the stopword list, over lowercased words.
fn stopword_share(lower: &[String]) -> f64 {
    let hits = lower.iter().filter(|w| STOPWORDS.contains(&w.as_str())).count();
    ratio(hits, lower.len())
}

/// `a / b` as f64, 0.0 when `b == 0`.
fn ratio(a: usize, b: usize) -> f64 {
    if b == 0 {
        0.0
    } else {
        count_f64(a) / count_f64(b)
    }
}

/// Small counts (under 2^53) to `f64` without a lossy-looking cast.
#[must_use]
pub fn count_f64(n: usize) -> f64 {
    u32::try_from(n).map_or(f64::from(u32::MAX), f64::from)
}

/// Population standard deviation (numpy default), of a list of counts.
fn pstdev(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let n = count_f64(values.len());
    let mean = values.iter().sum::<f64>() / n;
    let var = values.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / n;
    var.sqrt()
}

/// The 9 writing-style counts of one text, in [`COMBINER_FEATURES`] order (port of `style_features`).
#[must_use]
pub fn style_features(text: &str) -> [f64; 9] {
    let words: Vec<String> = word_tokens(text);
    let n = words.len().max(1);
    let sents: Vec<String> = sentence_chunks(text).into_iter().filter(|s| !s.trim().is_empty()).collect();
    let sent_lens: Vec<f64> = if sents.is_empty() {
        vec![0.0]
    } else {
        sents
            .iter()
            .map(|s| count_f64(s.split_whitespace().count()))
            .collect()
    };
    let mean_len = sent_lens.iter().sum::<f64>() / count_f64(sent_lens.len());
    let sd_len = pstdev(&sent_lens);
    let mean_word_len = if words.is_empty() {
        0.0
    } else {
        words.iter().map(|w| count_f64(w.chars().count())).sum::<f64>() / count_f64(n)
    };
    let lower: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
    let head = lower.get(..lower.len().min(200)).unwrap_or(&[]);
    let distinct: HashSet<&str> = head.iter().map(String::as_str).collect();
    let type_token = ratio(distinct.len(), head.len());
    let comma_rate = ratio(text.matches(',').count(), n);
    let long_word_share = ratio(words.iter().filter(|w| w.chars().count() > 7).count(), n);
    let contraction_rate = ratio(words.iter().filter(|w| w.contains('\'')).count(), n);
    let first_person = ["i", "me", "my", "we", "our"];
    let first_person_rate = ratio(
        lower.iter().filter(|w| first_person.contains(&w.as_str())).count(),
        n,
    );
    [
        mean_len,
        sd_len,
        mean_word_len,
        type_token,
        comma_rate,
        long_word_share,
        contraction_rate,
        first_person_rate,
        stopword_share(&lower),
    ]
}

/// One boosted tree of the combiner (`f` feature index or -1 for a leaf, `t` threshold, `l`/`r`
/// child, `v` leaf value).
#[derive(Debug, Clone, Deserialize)]
pub struct Tree {
    /// Feature index at each node (-1 = leaf).
    pub f: Vec<f64>,
    /// Threshold at each node.
    pub t: Vec<f64>,
    /// Left child index.
    pub l: Vec<f64>,
    /// Right child index.
    pub r: Vec<f64>,
    /// Leaf value.
    pub v: Vec<f64>,
}

/// The fitted combiner model from `combiner.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct Combiner {
    /// Fitted date used in the model version.
    pub fitted: Option<String>,
    /// Must equal [`COMBINER_FEATURES`] for the file to be used.
    pub features: Vec<String>,
    /// Starting score.
    pub baseline: f64,
    /// Boosted trees.
    pub trees: Vec<Tree>,
    /// Isotonic points `[score, p_ai]`.
    pub points: Vec<[f64; 2]>,
    /// Thresholds on the combined score.
    pub thresholds: CombinerThresholds,
}

/// Combined-score thresholds.
#[derive(Debug, Clone, Deserialize)]
pub struct CombinerThresholds {
    /// AI high confidence when score is at least this.
    pub ai_high: f64,
    /// AI moderate confidence when score is at least this.
    pub ai_moderate: f64,
    /// Human high confidence when score is at most this.
    pub human_high: f64,
    /// Human moderate confidence when score is at most this.
    pub human_moderate: f64,
}

/// Pick a slot from a float index vector without an unchecked index.
fn at(values: &[f64], i: usize) -> f64 {
    values.get(i).copied().unwrap_or(0.0)
}

impl Combiner {
    /// Walk one tree. Returns the leaf value; a damaged tree ends at the last safe value.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn tree_score(tree: &Tree, x: &[f64]) -> f64 {
        let mut i = 0_usize;
        for _ in 0..64 {
            let f = at(&tree.f, i);
            if f < 0.0 {
                break;
            }
            let fi = f as usize;
            let Some(slot) = x.get(fi).copied() else {
                break;
            };
            let next = if slot <= at(&tree.t, i) { at(&tree.l, i) } else { at(&tree.r, i) };
            let n = next as usize;
            if n >= tree.v.len() {
                break;
            }
            i = n;
        }
        at(&tree.v, i)
    }

    /// Combined score of one document (higher = more AI-like), or `None` when the model file is off
    /// or its feature list differs.
    #[must_use]
    pub fn score(&self, text: &str, vanguard_logit: f64) -> Option<f64> {
        if self.features != COMBINER_FEATURES {
            return None;
        }
        let style = style_features(text);
        let mut x = [0.0_f64; 10];
        x[0] = vanguard_logit;
        for (dst, value) in x.iter_mut().zip(style).skip(1) {
            *dst = value;
        }
        let mut s = self.baseline;
        for tree in &self.trees {
            s += Self::tree_score(tree, &x);
        }
        Some(s)
    }

    /// Map the combined score to P(AI).
    #[must_use]
    pub fn calibrate(&self, score: f64) -> f64 {
        interp(score, &self.points)
    }

    /// Confidence of a document class on the combined score (`None` for `mixed`).
    #[must_use]
    pub fn confidence(&self, score: f64, class: &str) -> Option<&'static str> {
        let t = &self.thresholds;
        match class {
            "ai" => Some(if score >= t.ai_high {
                "high"
            } else if score >= t.ai_moderate {
                "moderate"
            } else {
                "uncertain"
            }),
            "human" => Some(if score <= t.human_high {
                "high"
            } else if score <= t.human_moderate {
                "moderate"
            } else {
                "uncertain"
            }),
            _ => None,
        }
    }

    /// `combiner-<fitted>` for the model version string.
    #[must_use]
    pub fn version(&self) -> Option<String> {
        self.fitted.as_ref().map(|f| format!("combiner-{f}"))
    }
}

/// Mixed-document model features from sentence probabilities, word counts and P(AI) of the document.
/// Byte-for-byte the same statistics as `detect.mixed_features`.
#[must_use]
pub fn mixed_features(q: &[f64], wc: &[usize], p_doc: f64) -> HashMap<String, f64> {
    let tw: usize = wc.iter().sum();
    let tw_f = count_f64(tw).max(1.0);
    let share_ai: f64 = wc
        .iter()
        .zip(q)
        .filter(|(_, x)| **x >= 0.5)
        .map(|(w, _)| count_f64(*w))
        .sum::<f64>()
        / tw_f;
    let mut best = [0_usize; 2]; // [human, ai]
    let mut cur = 0_usize;
    let mut cur_lab: Option<bool> = None;
    for (w, x) in wc.iter().zip(q) {
        let lab = *x >= 0.5;
        cur = if cur_lab == Some(lab) { cur + *w } else { *w };
        cur_lab = Some(lab);
        let idx = usize::from(lab);
        if let Some(slot) = best.get_mut(idx)
            && cur > *slot
        {
            *slot = cur;
        }
    }
    let run_ai = count_f64(best[1]) / tw_f;
    let run_h = count_f64(best[0]) / tw_f;
    let mut qs = q.to_vec();
    qs.sort_by(f64::total_cmp);
    let n = qs.len();
    let lo = qs.get(n / 10).copied().unwrap_or(0.0);
    let hi = qs.get(n.saturating_sub(1 + n / 10)).copied().unwrap_or(0.0);
    let mut out = std::collections::HashMap::new();
    out.insert("balance".to_owned(), share_ai.min(1.0 - share_ai));
    out.insert("min_run".to_owned(), run_ai.min(run_h));
    out.insert("spread".to_owned(), logit(hi) - logit(lo));
    out.insert("p_doc_mid".to_owned(), 1.0 - (2.0 * p_doc - 1.0).abs());
    out
}

/// `detect.messages`: the message shown with a verdict key.
#[must_use]
pub fn result_message(key: &str) -> &'static str {
    match key {
        "result.ai.high" => "This text is very likely AI generated.",
        "result.ai.moderate" => "This text is likely AI generated.",
        "result.ai.uncertain" => "This text may be AI generated, but the signal is weak.",
        "result.mixed" => "This text likely mixes AI-generated and human-written parts.",
        "result.human.high" => "This text is very likely human written.",
        "result.human.moderate" => "This text is likely human written.",
        "result.human.uncertain" => "This text may be human written, but the signal is weak.",
        _ => "",
    }
}

/// Round a float to `digits` decimals (Python `round` shape for JSON; avoids -0.0).
#[must_use]
pub fn round_to(x: f64, digits: i32) -> f64 {
    let f = 10_f64.powi(digits);
    let r = (x * f).round() / f;
    if r == 0.0 { 0.0 } else { r }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_features_on_a_known_text() {
        // Hand-computed: 2 sentences, words: "The cat sat. Quick brown fox!" (6 words)
        let f = style_features("The cat sat. Quick brown fox!");
        assert!((f[0] - 3.0).abs() < 1e-12); // sent_len_mean
        assert!((f[1] - 0.0).abs() < 1e-12); // sent_len_sd
        assert!((f[4] - 0.0).abs() < 1e-12); // comma_rate
        assert!((f[5] - 0.0).abs() < 1e-12); // long_word_share
        assert!((f[7] - 0.0).abs() < 1e-12); // first_person_rate
        // stopwords: the (1) / 6
        assert!((f[8] - (1.0 / 6.0)).abs() < 1e-12);
    }

    #[test]
    fn pstdev_matches_numpy_population_form() {
        assert!((pstdev(&[3.0, 5.0]) - 1.0).abs() < 1e-12);
        assert!((pstdev(&[2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0]) - 2.0).abs() < 1e-12);
    }

    #[test]
    fn combiner_confidence_thresholds() {
        let c = Combiner {
            fitted: Some("2026-12-18".into()),
            features: COMBINER_FEATURES.iter().map(|s| (*s).to_owned()).collect(),
            baseline: 0.0,
            trees: vec![],
            points: vec![[0.0, 0.5]],
            thresholds: CombinerThresholds { ai_high: 2.0, ai_moderate: 0.0, human_high: -2.0, human_moderate: 0.0 },
        };
        assert_eq!(c.confidence(2.0, "ai"), Some("high"));
        assert_eq!(c.confidence(1.9, "ai"), Some("moderate"));
        assert_eq!(c.confidence(-0.1, "ai"), Some("uncertain"));
        assert_eq!(c.confidence(-2.0, "human"), Some("high"));
        assert_eq!(c.confidence(-1.9, "human"), Some("moderate"));
        assert_eq!(c.confidence(1.0, "mixed"), None);
        assert_eq!(c.version().as_deref(), Some("combiner-2026-12-18"));
    }

    #[test]
    fn combiner_with_wrong_features_is_off() {
        let c = Combiner {
            fitted: None,
            features: vec!["vanguard_logit".into()],
            baseline: 0.0,
            trees: vec![],
            points: vec![],
            thresholds: CombinerThresholds { ai_high: 1.0, ai_moderate: 0.0, human_high: -1.0, human_moderate: 0.0 },
        };
        assert!(c.score("any text", 1.0).is_none());
    }

    #[test]
    fn tree_walk_follows_thresholds_and_returns_leaf() {
        // root: f=0, t=0.5, l=1, r=2; leaves v[1]=-1, v[2]=1
        let tree = Tree {
            f: vec![0.0, -1.0, -1.0],
            t: vec![0.5, 0.0, 0.0],
            l: vec![0.0, 0.0, 0.0],
            r: vec![0.0, 0.0, 0.0],
            v: vec![0.0, -1.0, 1.0],
        };
        // left child index 1, right child index 2 need l[0]=1, r[0]=2
        let tree = Tree { l: vec![1.0, 0.0, 0.0], r: vec![2.0, 0.0, 0.0], ..tree };
        assert!((Combiner::tree_score(&tree, &[0.2]) + 1.0).abs() < 1e-12);
        assert!((Combiner::tree_score(&tree, &[0.9]) - 1.0).abs() < 1e-12);
        // equal to the threshold goes left (<=)
        assert!((Combiner::tree_score(&tree, &[0.5]) + 1.0).abs() < 1e-12);
    }

    #[test]
    fn mixed_features_are_zero_for_a_pure_human_document() {
        let q = [0.1, 0.2];
        let wc = [5, 5];
        let m = mixed_features(&q, &wc, 0.1);
        assert!((m["balance"] - 0.0).abs() < 1e-12);
        assert!((m["min_run"] - 0.0).abs() < 1e-12);
        assert!((m["p_doc_mid"] - 0.2).abs() < 1e-12);
    }

    #[test]
    fn result_messages_exist_for_all_keys() {
        assert_eq!(result_message("result.ai.high"), "This text is very likely AI generated.");
        assert!(result_message("result.unknown").is_empty());
    }
}
