//! Port of the vendored plagiarism algorithms in `engine/features/source-check/vendor/`:
//! `normalize.py` (text clean-up), `winnowing.py` (`blake2b`-64 fingerprints, rightmost-minimum winnowing)
//! and `seed_extend.py` (exact seeds, tolerant lookahead extension, merge, query-overlap dedupe).
//! Everything here is pure and deterministic; offsets are char indices.

use std::collections::{BTreeSet, HashMap, HashSet};

use regex::Regex;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// Collapse extraction whitespace and normalize to `NFC`: `normalize.normalize_text`.
#[must_use]
pub fn normalize_text(raw: &str) -> String {
    let nfc: String = raw.nfc().collect();
    let lf = nfc.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::with_capacity(lf.len());
    let mut in_hspace = false;
    for ch in lf.chars() {
        let horizontal = ch.is_whitespace() && ch != '\n';
        if horizontal {
            if !in_hspace {
                out.push(' ');
            }
            in_hspace = true;
        } else {
            in_hspace = false;
            out.push(ch);
        }
    }
    let lines: Vec<String> = out.split('\n').map(|l| l.trim().to_owned()).collect();
    let joined = lines.join("\n");
    let mut collapsed = String::with_capacity(joined.len());
    let mut newlines = 0_usize;
    for ch in joined.chars() {
        if ch == '\n' {
            newlines += 1;
            if newlines <= 2 {
                collapsed.push(ch);
            }
        } else {
            newlines = 0;
            collapsed.push(ch);
        }
    }
    collapsed.trim().to_owned()
}

/// Strip bracketed citation / editorial markers, then `NFKC`-fold, lowercase and collapse whitespace:
/// `winnowing._normalize`.
#[must_use]
pub fn normalize_for_fingerprint(text: &str) -> String {
    let nfkc: String = text.nfkc().collect();
    let marker = Regex::new(
        r"(?i)\[\s*(?:\d{1,4}|citation needed|clarification needed|verification needed|page needed|note\s*\d*|nb\s*\d*|dead link|sic|update|edit|by whom|according to whom|when|who|why|where)\??\s*\]",
    );
    let de_cited = match &marker {
        Ok(re) => re.replace_all(&nfkc, "").into_owned(),
        Err(_) => nfkc,
    };
    de_cited
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// `blake2b` with an 8 byte digest, read big-endian as a signed 64-bit int (`_hash_kgram`).
#[must_use]
pub fn hash_kgram(s: &str) -> i64 {
    let digest = blake2b_simd::Params::new().hash_length(8).hash(s.as_bytes());
    let Ok(bytes) = <[u8; 8]>::try_from(digest.as_bytes()) else {
        return 0;
    };
    i64::from_be_bytes(bytes)
}

/// Rightmost-minimum winnowing (`_winnow`): a sorted, deduplicated list of selected hashes.
#[must_use]
pub fn winnow(hashes: &[i64], w: usize) -> Vec<i64> {
    if hashes.is_empty() {
        return Vec::new();
    }
    let w = w.max(1);
    if hashes.len() <= w {
        return hashes.iter().copied().min().map_or_else(Vec::new, |m| vec![m]);
    }
    let mut selected: BTreeSet<i64> = BTreeSet::new();
    let mut last_emitted: Option<usize> = None;
    let windows = hashes.len() - w + 1;
    for start in 0..windows {
        let mut min_pos = start;
        for j in (start + 1)..(start + w) {
            let (Some(a), Some(b)) = (hashes.get(j), hashes.get(min_pos)) else { continue };
            if a <= b {
                min_pos = j;
            }
        }
        if last_emitted != Some(min_pos) {
            if let Some(v) = hashes.get(min_pos) {
                selected.insert(*v);
            }
            last_emitted = Some(min_pos);
        }
    }
    selected.into_iter().collect()
}

/// Winnowing fingerprint of `text` with k-gram length `k` and window `w` (`fingerprint`).
#[must_use]
pub fn fingerprint(text: &str, k: usize, w: usize) -> Vec<i64> {
    let normalized = normalize_for_fingerprint(text);
    let chars: Vec<char> = normalized.chars().collect();
    if k == 0 || chars.len() < k {
        return Vec::new();
    }
    let mut hashes = Vec::with_capacity(chars.len() - k + 1);
    for i in 0..=(chars.len() - k) {
        let gram: String = chars.get(i..i + k).map_or_else(String::new, |s| s.iter().collect());
        hashes.push(hash_kgram(&gram));
    }
    winnow(&hashes, w)
}

/// A seed or passage on the query/candidate grid (char offsets into the chunk texts).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    /// Query start.
    pub q_start: usize,
    /// Query end.
    pub q_end: usize,
    /// Candidate start.
    pub c_start: usize,
    /// Candidate end.
    pub c_end: usize,
}

/// An aligned passage for one candidate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Passage {
    /// Index of the candidate in the input list.
    pub candidate: usize,
    /// Query start.
    pub query_start: usize,
    /// Query end.
    pub query_end: usize,
    /// Candidate start.
    pub candidate_start: usize,
    /// Candidate end.
    pub candidate_end: usize,
    /// Matching chars / aligned length.
    pub score: f64,
}

const EXTEND_LOOKAHEAD: usize = 20;
const MERGE_GAP: usize = 20;

#[allow(clippy::many_single_char_names)]
fn extend_exact_left(q: &[char], c: &[char], qi: usize, ci: usize) -> usize {
    let mut n = 0_usize;
    while qi > n && ci > n {
        let (Some(a), Some(b)) = (q.get(qi - n - 1), c.get(ci - n - 1)) else { break };
        if a != b {
            break;
        }
        n += 1;
    }
    n
}

#[allow(clippy::many_single_char_names)]
fn extend_exact_right(q: &[char], c: &[char], qi: usize, ci: usize) -> usize {
    let mut n = 0_usize;
    while let (Some(a), Some(b)) = (q.get(qi + n), c.get(ci + n)) {
        if a != b {
            break;
        }
        n += 1;
    }
    n
}

#[allow(clippy::many_single_char_names)]
fn find_seeds(query: &[char], candidate: &[char], min_seed_len: usize) -> Vec<Span> {
    if min_seed_len == 0 || query.len() < min_seed_len || candidate.len() < min_seed_len {
        return Vec::new();
    }
    let mut index: HashMap<String, Vec<usize>> = HashMap::new();
    for i in 0..=(candidate.len() - min_seed_len) {
        let key: String = candidate.get(i..i + min_seed_len).map_or_else(String::new, |s| s.iter().collect());
        index.entry(key).or_default().push(i);
    }
    let mut seen: HashSet<(usize, usize)> = HashSet::new();
    let mut seeds: Vec<Span> = Vec::new();
    let mut qi = 0_usize;
    while qi + min_seed_len <= query.len() {
        let window: String = query.get(qi..qi + min_seed_len).map_or_else(String::new, |s| s.iter().collect());
        let Some(positions) = index.get(&window) else {
            qi += 1;
            continue;
        };
        let mut longest = 0_usize;
        for c_pos in positions {
            let left = extend_exact_left(query, candidate, qi, *c_pos);
            let right = extend_exact_right(query, candidate, qi + min_seed_len, c_pos + min_seed_len);
            let q_start = qi - left;
            let c_start = c_pos - left;
            let total = min_seed_len + left + right;
            if !seen.insert((q_start, c_start)) {
                longest = longest.max(total);
                continue;
            }
            seeds.push(Span { q_start, q_end: q_start + total, c_start, c_end: c_start + total });
            longest = longest.max(total);
        }
        qi += longest.saturating_sub(min_seed_len) + 1;
    }
    seeds
}

fn match_ratio(a: &[char], b: &[char]) -> f64 {
    if a.is_empty() {
        return 0.0;
    }
    let same = a.iter().zip(b).filter(|(x, y)| x == y).count();
    f64::from(u32::try_from(same).unwrap_or(u32::MAX)) / f64::from(u32::try_from(a.len()).unwrap_or(u32::MAX))
}

fn extend_tolerant(seed: Span, q: &[char], c: &[char], tolerance: f64) -> Span {
    let (mut q_end, mut c_end) = (seed.q_end, seed.c_end);
    while q_end + EXTEND_LOOKAHEAD <= q.len() && c_end + EXTEND_LOOKAHEAD <= c.len() {
        let qw = q.get(q_end..q_end + EXTEND_LOOKAHEAD).unwrap_or(&[]);
        let cw = c.get(c_end..c_end + EXTEND_LOOKAHEAD).unwrap_or(&[]);
        if match_ratio(qw, cw) >= tolerance {
            q_end += EXTEND_LOOKAHEAD;
            c_end += EXTEND_LOOKAHEAD;
        } else {
            break;
        }
    }
    let (mut q_start, mut c_start) = (seed.q_start, seed.c_start);
    while q_start >= EXTEND_LOOKAHEAD && c_start >= EXTEND_LOOKAHEAD {
        let qw = q.get(q_start - EXTEND_LOOKAHEAD..q_start).unwrap_or(&[]);
        let cw = c.get(c_start - EXTEND_LOOKAHEAD..c_start).unwrap_or(&[]);
        if match_ratio(qw, cw) >= tolerance {
            q_start -= EXTEND_LOOKAHEAD;
            c_start -= EXTEND_LOOKAHEAD;
        } else {
            break;
        }
    }
    Span { q_start, q_end, c_start, c_end }
}

#[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)]
fn merge(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by_key(|s| (s.q_start, s.c_start));
    let mut merged: Vec<Span> = Vec::new();
    for cur in spans {
        if let Some(last) = merged.last_mut() {
            let same_diag = (cur.c_start as i64 - cur.q_start as i64) == (last.c_start as i64 - last.q_start as i64);
            if same_diag && cur.q_start <= last.q_end + MERGE_GAP {
                last.q_end = last.q_end.max(cur.q_end);
                last.c_end = last.c_end.max(cur.c_end);
                continue;
            }
        }
        merged.push(cur);
    }
    merged
}

#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn dedupe(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by_key(|s| std::cmp::Reverse(s.q_end.saturating_sub(s.q_start)));
    let mut kept: Vec<Span> = Vec::new();
    for cur in spans {
        let len = cur.q_end.saturating_sub(cur.q_start);
        if len == 0 {
            continue;
        }
        let subsumed = kept.iter().any(|k| {
            let overlap = k.q_end.min(cur.q_end).saturating_sub(k.q_start.max(cur.q_start));
            overlap as f64 / len as f64 > 0.5
        });
        if !subsumed {
            kept.push(cur);
        }
    }
    kept
}

/// `seed_extend.align` for one query against several candidate texts.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn align(query_text: &str, candidates: &[&str], min_seed_len: usize, min_passage_len: usize, tolerance: f64) -> Vec<Passage> {
    if query_text.is_empty() || query_text.chars().count() < min_seed_len {
        return Vec::new();
    }
    let q: Vec<char> = query_text.chars().collect();
    let mut out: Vec<Passage> = Vec::new();
    for (idx, cand_text) in candidates.iter().enumerate() {
        let c: Vec<char> = cand_text.chars().collect();
        if c.len() < min_seed_len {
            continue;
        }
        let seeds = find_seeds(&q, &c, min_seed_len);
        if seeds.is_empty() {
            continue;
        }
        let extended: Vec<Span> = seeds.into_iter().map(|s| extend_tolerant(s, &q, &c, tolerance)).collect();
        for span in dedupe(merge(extended)) {
            let q_len = span.q_end - span.q_start;
            if q_len < min_passage_len {
                continue;
            }
            let qs = q.get(span.q_start..span.q_end).unwrap_or(&[]);
            let cs = c.get(span.c_start..span.c_end).unwrap_or(&[]);
            let matches = qs.iter().zip(cs).filter(|(a, b)| a == b).count();
            let aligned = qs.len().max(cs.len());
            let score = if aligned == 0 { 0.0 } else { matches as f64 / aligned as f64 };
            out.push(Passage {
                candidate: idx,
                query_start: span.q_start,
                query_end: span.q_end,
                candidate_start: span.c_start,
                candidate_end: span.c_end,
                score,
            });
        }
    }
    out.sort_by_key(|p| (p.query_start, p.candidate, p.candidate_start));
    out
}

/// True when the string is `NFC` (used to check the normalize helper without extra deps).
#[must_use]
pub fn is_nfc(s: &str) -> bool {
    s.nfc().collect::<String>() == s && !s.chars().any(is_combining_mark)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_text_matches_python() {
        assert_eq!(normalize_text(" Hello  World.\r\n\n\n  Next "), "Hello World.\n\nNext");
    }

    #[test]
    fn fingerprint_normalize_matches_python() {
        assert_eq!(normalize_for_fingerprint(" Hello  World.\r\n\n\n  [12] Next "), "hello world. next");
    }

    #[test]
    fn fingerprint_is_stable_and_matches_python() {
        let t = "The quick brown fox jumps over the lazy dog. ".repeat(3);
        let fp = fingerprint(&t, 5, 8);
        assert_eq!(fp.len(), 11);
        assert_eq!(
            fp.first_chunk::<3>(),
            Some(&[-8_876_451_948_289_934_667_i64, -8_780_309_644_475_282_121, -8_528_829_084_935_871_532])
        );
        assert!(fp.windows(2).all(|w| w.first() <= w.get(1)));
    }

    #[test]
    fn short_text_returns_no_fingerprints() {
        assert!(fingerprint("shor", 5, 8).is_empty());
    }

    #[test]
    fn fewer_hashes_than_window_emits_the_minimum() {
        assert_eq!(fingerprint("short", 5, 8), vec![1_756_914_682_159_862_481_i64]);
    }

    #[test]
    fn align_finds_the_verbatim_passage() {
        let q = "the quick brown fox jumps over the lazy dog in the park today and runs away";
        let c = "nothing here at all the quick brown fox jumps over the lazy dog and then the end of the story comes now";
        let res = align(q, &[c], 10, 10, 0.85);
        assert_eq!(res.len(), 1);
        let p = res.first().copied();
        assert_eq!(p.map(|x| (x.query_start, x.query_end, x.candidate_start, x.candidate_end)), Some((0, 44, 20, 64)));
        assert!((p.map(|x| x.score).unwrap_or(0.0) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn align_on_unrelated_text_is_empty() {
        assert!(align("alpha beta gamma delta epsilon", &["zeta eta theta iota kappa"], 5, 5, 0.85).is_empty());
    }

    #[test]
    fn normalization_is_nfc() {
        let composed = normalize_text("e\u{0301}cole");
        assert_eq!(composed, "\u{00E9}cole");
        assert!(is_nfc(&composed));
    }
}
