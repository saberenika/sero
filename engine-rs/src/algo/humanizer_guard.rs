//! Humanizer meaning-check guardrails, ported from `hz_core.py` in pure Rust.
//!
//! The model's checklist answer is untrusted: every flag must carry evidence that really is in the text.
//! A `changed` flag counts only when its rewrite quote is in the rewrite AND its original quote is in the
//! original; a `missing` flag counts only when the point's original words are gone from the rewrite; an
//! `unclear` sentence counts only when its quote is in the rewrite. Numbers are checked by code: every
//! numeric token of the original (list labels and ordinals excepted) must still be present.

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::segment;

/// A point of the original checklist.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Point {
    /// Short statement of the idea.
    pub point: String,
    /// Exact words of the original that carry it.
    pub quote: String,
}

/// One verdict of the model for a point.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct Verdict {
    /// 1-based point number.
    #[serde(default)]
    pub n: i64,
    /// `kept`, `changed` or `missing`.
    #[serde(default)]
    pub verdict: String,
    /// Quote from the rewrite.
    #[serde(default)]
    pub quote: String,
    /// Original words contradicted or dropped (for `changed`).
    #[serde(default)]
    pub original: String,
    /// Short reason.
    #[serde(default)]
    pub why: String,
}

/// An `unclear` sentence flag.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct Unclear {
    /// Exact sentence of the rewrite.
    #[serde(default)]
    pub quote: String,
    /// Short reason.
    #[serde(default)]
    pub why: String,
}

/// The parsed checklist answer of the judge model (`CHECK_SCHEMA`).
#[derive(Debug, Clone, Deserialize, Default)]
pub struct CheckReply {
    /// One verdict per point.
    #[serde(default)]
    pub points: Vec<Verdict>,
    /// Sentences the judge finds unclear.
    #[serde(default)]
    pub unclear: Vec<Unclear>,
}

/// Result of the deterministic check.
#[derive(Debug, Clone, Serialize)]
pub struct CheckResult {
    /// Number of points.
    pub total: usize,
    /// Points still kept after the evidence filter.
    pub kept: usize,
    /// Issues, in the same dict shapes as the Python engine.
    pub issues: Vec<Value>,
}

const NUM_WORDS: [&str; 21] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
    "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen", "twenty",
];

/// Lower case, straight quotes, `[a-z0-9']+` tokens joined by one space: the form quotes are compared in.
#[must_use]
pub fn norm(text: &str) -> String {
    let lower = text
        .to_lowercase()
        .replace(['\u{2019}', '\u{2018}'], "'")
        .replace(['\u{201C}', '\u{201D}'], "\"");
    let mut tokens: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in lower.chars() {
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '\'' {
            cur.push(ch);
        } else if !cur.is_empty() {
            tokens.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens.join(" ")
}

/// Whether `quote` is really in `text` (after [`norm`]).
#[must_use]
pub fn found(quote: &str, text: &str) -> bool {
    let q = norm(quote);
    !q.is_empty() && norm(text).contains(&q)
}

/// Remove list labels (`2. ` at the start of a line or after `.`, `!`, `?`, `:`, `;` and a space).
fn strip_labels(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<char> = Vec::with_capacity(chars.len());
    let mut i = 0_usize;
    while i < chars.len() {
        let Some(&c) = chars.get(i) else { break };
        if c.is_ascii_digit() {
            let mut j = i;
            while j < chars.len() && j - i < 2 && chars.get(j).is_some_and(char::is_ascii_digit) {
                j += 1;
            }
            let label = chars.get(j).is_some_and(|d| *d == '.' || *d == ')')
                && chars.get(j + 1).is_some_and(|c| c.is_whitespace())
                && {
                    let before = out.last().copied();
                    let prev2 = out.len().checked_sub(2).and_then(|k| out.get(k).copied());
                    before.is_none()
                        || before == Some('\n')
                        || (before.is_some_and(char::is_whitespace)
                            && prev2.is_some_and(|p| matches!(p, '.' | '!' | '?' | ':' | ';')))
                };
            if label {
                out.push(' ');
                i = j + 1;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out.into_iter().collect()
}

/// Numeric tokens of `text`, ordinals and list labels removed, commas dropped and trailing `.`/`,` trimmed.
/// Same output as `hz_core._numbers`.
#[must_use]
pub fn numbers(text: &str) -> Vec<String> {
    let unlabeled = strip_labels(text);
    let ordinal = Regex::new(r"(?i)\d+(?:st|nd|rd|th)\b").ok();
    let cleaned = match &ordinal {
        Some(re) => re.replace_all(&unlabeled, " ").into_owned(),
        None => unlabeled,
    };
    let Ok(num_re) = Regex::new(r"\d[\d,.]*\d|\d") else {
        return Vec::new();
    };
    num_re
        .find_iter(&cleaned)
        .map(|m| m.as_str().trim_end_matches(['.', ',']).replace(',', ""))
        .collect()
}

/// True when a number of the original is still in the rewrite, as digits or as an English word
/// (for a small integer under 21).
#[must_use]
#[allow(clippy::implicit_hasher)]
pub fn number_kept(n: &str, rewrite: &str, rewrite_nums: &std::collections::HashSet<String>) -> bool {
    if rewrite_nums.contains(n) {
        return true;
    }
    if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())
        && let Ok(v) = n.parse::<usize>()
        && let Some(word) = NUM_WORDS.get(v)
    {
        let re = Regex::new(&format!(r"(?i)\b{}\b", regex::escape(word))).ok();
        return re.is_some_and(|r| r.is_match(rewrite));
    }
    false
}

/// Whole sentences of `original` that the quote touches: used for the "source" the repair prompt reads.
#[must_use]
pub fn context(quote: &str, original: &str) -> String {
    let q: Vec<String> = norm(quote).split_whitespace().map(str::to_owned).collect();
    let mut heads: Vec<String> = Vec::new();
    if q.is_empty() {
        heads.push(String::new());
    } else {
        let n_windows = q.len().saturating_sub(3).max(1);
        for i in 0..n_windows {
            let head = q.get(i..(i + 4).min(q.len())).unwrap_or(&[]).join(" ");
            heads.push(head);
        }
    }
    let hit: Vec<String> = segment::sentences(original, None)
        .into_iter()
        .filter(|s| {
            let ns = norm(&s.text);
            heads.iter().any(|h| !h.is_empty() && ns.contains(h.as_str()))
        })
        .map(|s| s.text)
        .collect();
    if hit.is_empty() { quote.to_owned() } else { hit.join(" ") }
}

/// Deterministic meaning check: numbers by code, then the model's flags filtered by real evidence.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn check_meaning(original: &str, rewrite: &str, points: &[Point], reply: Option<&CheckReply>) -> CheckResult {
    let mut issues: Vec<Value> = Vec::new();
    let nums_src = numbers(original);
    let nums_out: std::collections::HashSet<String> = numbers(rewrite).into_iter().collect();
    let mut seen: Vec<&String> = Vec::new();
    for n in &nums_src {
        if seen.contains(&n) {
            continue;
        }
        seen.push(n);
        if !number_kept(n, rewrite, &nums_out) {
            issues.push(json!({"kind": "number", "line": format!("The number {n} is missing.")}));
        }
    }
    let mut kept = points.len();
    if let Some(reply) = reply {
        for v in &reply.points {
            let Some(idx) = usize::try_from(v.n.checked_sub(1).unwrap_or(-1)).ok() else {
                continue;
            };
            if idx >= points.len() || v.verdict == "kept" {
                continue;
            }
            if v.verdict == "changed" && !(found(&v.quote, rewrite) && found(&v.original, original)) {
                continue; // a change needs both sides quoted for real
            }
            if v.verdict == "missing" && points.get(idx).is_some_and(|p| found(&p.quote, rewrite)) {
                continue; // the original words are still there
            }
            let Some(point) = points.get(idx) else { continue };
            kept = kept.saturating_sub(1);
            let line = format!(
                "{}: {}",
                if v.verdict == "changed" { "Changed" } else { "Missing" },
                point.point
            );
            issues.push(json!({
                "kind": v.verdict,
                "n": v.n,
                "point": point.point,
                "quote": v.quote,
                "source": context(&point.quote, original),
                "line": line,
            }));
        }
        for u in &reply.unclear {
            if found(&u.quote, rewrite) {
                let short: String = u.quote.trim().chars().take(120).collect();
                issues.push(json!({"kind": "unclear", "quote": u.quote, "line": format!("Unclear: \u{201C}{short}\u{201D}")}));
            }
        }
    }
    CheckResult { total: points.len(), kept, issues }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const ORIGINAL: &str = "The city council approved the new budget on Tuesday. It adds 12 buses to the fleet and repairs 3 bridges. Critics said the plan costs too much. Work starts in March 2025.";
    const POINTS_RAW: [(&str, &str); 4] = [
        ("The council approved the budget on Tuesday", "approved the new budget on Tuesday"),
        ("The plan adds 12 buses and repairs 3 bridges", "adds 12 buses to the fleet and repairs 3 bridges"),
        ("Critics said it costs too much", "Critics said the plan costs too much"),
        ("Work starts in March 2025", "Work starts in March 2025"),
    ];

    fn points() -> Vec<Point> {
        POINTS_RAW
            .iter()
            .map(|(p, q)| Point { point: (*p).to_owned(), quote: (*q).to_owned() })
            .collect()
    }

    fn reply(points_v: Vec<Verdict>, unclear: Vec<Unclear>) -> CheckReply {
        CheckReply { points: points_v, unclear }
    }

    fn v(n: i64, verdict: &str, quote: &str, original: &str) -> Verdict {
        Verdict { n, verdict: verdict.to_owned(), quote: quote.to_owned(), original: original.to_owned(), why: String::new() }
    }

    #[test]
    fn quotes_match_after_normalisation_only() {
        assert!(found("The plan costs too much", "critics said THE plan   costs too much."));
        assert!(found("it\u{2019}s", "it's fine"));
        assert!(!found("not in the text", ORIGINAL));
        assert!(!found("", ORIGINAL));
    }

    #[test]
    fn numbers_ignore_list_labels_and_ordinals() {
        let nums = numbers("1. First point\n2. Second point\nIn the 17th century, 3,000 people paid 12.5 dollars.");
        assert_eq!(nums, vec!["3000", "12.5"]);
    }

    #[test]
    fn number_word_counts_as_kept() {
        let nums: HashSet<String> = numbers("It adds twelve buses.").into_iter().collect();
        assert!(number_kept("12", "It adds twelve buses.", &nums));
        assert!(!number_kept("12", "It adds buses.", &HashSet::new()));
        assert!(number_kept("3000", "3,000 people", &numbers("3,000 people").into_iter().collect()));
    }

    #[test]
    fn case1_changed_number_is_flagged_by_code() {
        let rewrite = "The city council approved the new budget on Tuesday. It adds 20 buses to the fleet and repairs 3 bridges. Critics said the plan costs too much. Work starts in March 2025.";
        let r = check_meaning(ORIGINAL, rewrite, &points(), None);
        let kinds: Vec<&str> = r.issues.iter().filter_map(|i| i["kind"].as_str()).collect();
        assert!(kinds.contains(&"number"));
        assert!(r.issues.iter().any(|i| i["line"] == "The number 12 is missing."));
    }

    #[test]
    fn case2_reversed_claim_is_flagged_when_quotes_are_real() {
        let rewrite = "The city council approved the new budget on Tuesday. It adds 12 buses to the fleet and repairs 3 bridges. Critics said the plan is a bargain. Work starts in March 2025.";
        let flags = vec![v(3, "changed", "the plan is a bargain", "the plan costs too much")];
        let r = check_meaning(ORIGINAL, rewrite, &points(), Some(&reply(flags, vec![])));
        assert_eq!(r.kept, 3);
        let changed: Vec<&Value> = r.issues.iter().filter(|i| i["kind"] == "changed").collect();
        assert_eq!(changed.len(), 1);
        assert_eq!(changed.first().and_then(|i| i["n"].as_i64()), Some(3));
    }

    #[test]
    fn case3_dropped_sentence_is_flagged_missing() {
        let rewrite = "The city council approved the new budget on Tuesday. It adds 12 buses to the fleet and repairs 3 bridges. Critics said the plan costs too much.";
        let flags = vec![v(4, "missing", "", "")];
        let r = check_meaning(ORIGINAL, rewrite, &points(), Some(&reply(flags, vec![])));
        assert_eq!(r.kept, 3);
        assert!(r.issues.iter().any(|i| i["kind"] == "missing" && i["n"] == 4));
    }

    #[test]
    fn case4_false_positive_quote_hallucination_is_discarded() {
        // Changed quote invented by the model (not in the rewrite) -> dropped, point stays kept.
        let rewrite = "The city council approved the new budget on Tuesday. It adds 12 buses to the fleet and repairs 3 bridges. Critics said the plan is a bargain. Work starts in March 2025.";
        let flags = vec![v(3, "changed", "the plan is a disaster for taxpayers", "the plan costs too much")];
        let r = check_meaning(ORIGINAL, rewrite, &points(), Some(&reply(flags, vec![])));
        assert_eq!(r.kept, 4);
        assert!(r.issues.is_empty());
    }

    #[test]
    fn original_quote_must_be_real_too() {
        let rewrite = "The city council approved the new budget on Tuesday. It adds 12 buses to the fleet and repairs 3 bridges. Critics said the plan costs a fortune. Work starts in March 2025.";
        let flags = vec![v(3, "changed", "the plan costs a fortune", "the plan costs an arm and a leg")];
        let r = check_meaning(ORIGINAL, rewrite, &points(), Some(&reply(flags, vec![])));
        assert_eq!(r.kept, 4);
    }

    #[test]
    fn missing_flag_dropped_when_the_original_words_remain() {
        let flags = vec![v(2, "missing", "", "")];
        let r = check_meaning(ORIGINAL, ORIGINAL, &points(), Some(&reply(flags, vec![])));
        assert_eq!(r.kept, 4);
        assert!(r.issues.is_empty());
    }

    #[test]
    fn kept_and_out_of_range_flags_are_ignored() {
        let flags = vec![v(1, "kept", "", ""), v(0, "missing", "", ""), v(99, "changed", "x", "y")];
        let r = check_meaning(ORIGINAL, ORIGINAL, &points(), Some(&reply(flags, vec![])));
        assert_eq!(r.kept, 4);
        assert!(r.issues.is_empty());
    }

    #[test]
    fn unclear_counts_only_with_its_quote_in_the_rewrite() {
        let rewrite = "The city council approved the new budget on Tuesday. It adds 12 buses to the fleet and repairs 3 bridges. Critics said the plan costs too much. Work starts in March 2025.";
        let flags = vec![
            Unclear { quote: "Critics said the plan costs too much.".into(), why: "odd".into() },
            Unclear { quote: "Invented sentence here.".into(), why: "?".into() },
        ];
        let r = check_meaning(ORIGINAL, rewrite, &points(), Some(&reply(vec![], flags)));
        let unclear: Vec<&Value> = r.issues.iter().filter(|i| i["kind"] == "unclear").collect();
        assert_eq!(unclear.len(), 1);
        assert_eq!(r.kept, 4);
    }

    #[test]
    fn numbers_in_the_original_are_all_kept_when_unchanged() {
        let r = check_meaning(ORIGINAL, ORIGINAL, &points(), None);
        assert!(r.issues.is_empty());
        assert_eq!(r.total, 4);
    }
}
