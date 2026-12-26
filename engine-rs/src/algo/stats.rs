//! Writing statistics (`litmus_engine/stats.py`): sentence length spread, readability and AI vocabulary.
//! No model calls; everything here is pure.

use std::collections::HashSet;

use serde_json::{Value, json};

use super::segment::{self, Span};
use super::vocab::AiVocab;

/// Round half to even, like Python's `round(x, digits)`.
#[must_use]
pub fn round_half_even(x: f64, digits: i32) -> f64 {
    let f = 10_f64.powi(digits);
    let r = (x * f).round_ties_even() / f;
    if r == 0.0 { 0.0 } else { r }
}

/// Small count to f64 without a plain lossy cast.
#[must_use]
pub fn n_f64(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

/// Number of syllables in a word, the `syllables` rule of `stats.py`: strip one trailing `es`, `ed` or
/// `e` (unless that empties the word), then count runs of `[aeiouy]`, at least one.
#[must_use]
pub fn syllables(word: &str) -> usize {
    let w = word.to_lowercase();
    if w.chars().count() <= 3 {
        return 1;
    }
    let mut base: &str = &w;
    for suffix in ["es", "ed", "e"] {
        if let Some(stripped) = w.strip_suffix(suffix)
            && !stripped.is_empty()
        {
            base = stripped;
            break;
        }
    }
    let mut runs = 0_usize;
    let mut in_run = false;
    for c in base.chars() {
        let vowel = matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y');
        if vowel && !in_run {
            runs += 1;
        }
        in_run = vowel;
    }
    runs.max(1)
}

/// `statistics.pstdev` over word counts.
fn pstdev(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let n = n_f64(values.len());
    let mean = values.iter().sum::<f64>() / n;
    (values.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / n).sqrt()
}

/// All writing statistics of a text, shaped like `stats.compute()`.
#[must_use]
pub fn compute(text: &str, vocab: &AiVocab) -> Value {
    compute_with(text, &segment::paragraphs(text), &segment::sentences(text, None), vocab)
}

/// The same with pre-computed spans (the detector already has them).
#[must_use]
#[allow(clippy::too_many_lines, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn compute_with(text: &str, paras: &[Span], sents: &[Span], vocab: &AiVocab) -> Value {
    let words = segment::words(text);
    let n_words = words.len();
    let sent_word_counts: Vec<usize> = sents.iter().map(|s| segment::words(&s.text).len()).collect();
    let mut sent_lens: Vec<f64> = sent_word_counts.iter().map(|n| n_f64(*n)).collect();
    if sent_lens.is_empty() {
        sent_lens.push(0.0);
    }
    let longest_words = sent_word_counts.iter().copied().max().unwrap_or(0);
    let shortest_words = sent_word_counts.iter().copied().min().unwrap_or(0);
    let n_sents = sents.len();
    let syl: usize = words.iter().map(|w| syllables(w)).sum();
    let mean_len = sent_lens.iter().sum::<f64>() / n_f64(sent_lens.len());
    let sd_len = if sent_lens.len() > 1 { pstdev(&sent_lens) } else { 0.0 };
    let lower: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
    let distinct: HashSet<&str> = lower.iter().map(String::as_str).collect();
    let ttr = if n_words > 0 { n_f64(distinct.len()) / n_f64(n_words) } else { 0.0 };
    let win = 50_usize;
    let mattr = if n_words > win {
        let mut sums = Vec::new();
        let mut i = 0_usize;
        while i + win <= n_words {
            let slice = lower.get(i..i + win).unwrap_or(&[]);
            let set: HashSet<&str> = slice.iter().map(String::as_str).collect();
            sums.push(n_f64(set.len()) / n_f64(win));
            i += 5;
        }
        if sums.is_empty() { ttr } else { sums.iter().sum::<f64>() / n_f64(sums.len()) }
    } else {
        ttr
    };
    let (fre, fkg) = if n_words > 0 && n_sents > 0 {
        let wps = n_f64(n_words) / n_f64(n_sents);
        let spw = n_f64(syl) / n_f64(n_words);
        (
            Some(206.835 - 1.015 * wps - 84.6 * spw),
            Some(0.39 * wps + 11.8 * spw - 15.59),
        )
    } else {
        (None, None)
    };
    let hits = vocab.hits(text, 50);
    let total: usize = hits.iter().map(|h| h.count).sum();
    let avg_word_len = if n_words > 0 {
        n_f64(words.iter().map(|w| w.chars().count()).sum::<usize>()) / n_f64(n_words)
    } else {
        0.0
    };
    let opt_round = |v: Option<f64>, d: i32| v.map_or(Value::Null, |x| json!(round_half_even(x, d)));
    json!({
        "words": n_words,
        "characters": text.chars().count(),
        "characters_no_spaces": text.chars().filter(|c| !c.is_whitespace()).count(),
        "sentences": n_sents,
        "paragraphs": paras.len(),
        "avg_words_per_sentence": round_half_even(mean_len, 2),
        "sentence_length_sd": round_half_even(sd_len, 2),
        "burstiness": if mean_len > 0.0 { round_half_even(sd_len / mean_len, 3) } else { 0.0 },
        "longest_sentence_words": longest_words,
        "shortest_sentence_words": shortest_words,
        "avg_word_length": round_half_even(avg_word_len, 2),
        "type_token_ratio": round_half_even(ttr, 3),
        "mattr_50": round_half_even(mattr, 3),
        "flesch_reading_ease": opt_round(fre, 1),
        "flesch_kincaid_grade": opt_round(fkg, 1),
        "reading_time_seconds": (n_f64(n_words) / 238.0 * 60.0).ceil() as i64,
        "speaking_time_seconds": (n_f64(n_words) / 150.0 * 60.0).ceil() as i64,
        "ai_vocab": {
            "hits": hits,
            "total": total,
            "per_1000_words": if n_words > 0 { round_half_even(1000.0 * n_f64(total) / n_f64(n_words), 2) } else { 0.0 },
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn empty_vocab() -> AiVocab {
        AiVocab::from_words(&HashMap::new())
    }

    #[test]
    fn syllables_follow_the_python_rule() {
        assert_eq!(syllables("cat"), 1);
        assert_eq!(syllables("hello"), 2);
        assert_eq!(syllables("beautiful"), 3);
        // trailing "e" stripped: "make" (4 chars) -> "mak" -> 1 vowel run
        assert_eq!(syllables("make"), 1);
        // "created" -> "creat" -> one vowel run ("ea")
        assert_eq!(syllables("created"), 1);
    }

    #[test]
    fn stats_on_a_short_text_match_hand_computed_values() {
        let text = "The cat sat on the mat. The dog ran fast!";
        let v = compute(text, &empty_vocab());
        assert_eq!(v["words"], 10);
        assert_eq!(v["sentences"], 2);
        assert_eq!(v["paragraphs"], 1);
        assert_eq!(v["avg_words_per_sentence"], 5.0);
        assert_eq!(v["sentence_length_sd"], 1.0);
        assert_eq!(v["burstiness"], 0.2);
        assert_eq!(v["longest_sentence_words"], 6);
        assert_eq!(v["shortest_sentence_words"], 4);
        assert_eq!(v["characters"], text.chars().count());
        assert_eq!(v["reading_time_seconds"], 3);
        assert_eq!(v["ai_vocab"]["total"], 0);
    }

    #[test]
    fn rounding_is_half_even() {
        assert!((round_half_even(2.5, 0) - 2.0).abs() < 1e-9);
        assert!((round_half_even(3.5, 0) - 4.0).abs() < 1e-9);
        assert!((round_half_even(1.005, 2) - 1.0).abs() < 1e-9);
    }
}
