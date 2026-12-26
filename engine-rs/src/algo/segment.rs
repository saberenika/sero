//! Paragraph, sentence and word spans with character offsets, ported from `litmus_engine/segment.py`.
//! Offsets are Unicode scalar (char) indices, like Python string indices, so they match the Python engine
//! and `docs/ENGINE.md`.

/// A paragraph or sentence span into the original text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    /// First char index.
    pub start: usize,
    /// End char index (exclusive).
    pub end: usize,
    /// The span text.
    pub text: String,
    /// Paragraph index (sentences only).
    pub paragraph: usize,
}

/// Abbreviations whose final period does not end a sentence (`etc` is left out on purpose).
const ABBREV: [&str; 52] = [
    "mr", "mrs", "ms", "dr", "prof", "sr", "jr", "st", "mt", "vs", "e.g", "i.e", "cf", "al", "fig", "figs",
    "nos", "vol", "vols", "pp", "eds", "inc", "ltd", "co", "corp", "dept", "univ", "sen", "rep", "rev", "lt",
    "col", "sgt", "capt", "cmdr", "adm", "jan", "feb", "mar", "apr", "jun", "jul", "aug", "sep", "oct", "nov",
    "dec", "approx", "u.s", "u.k", "u.n", "e.u",
];

/// A word character for the segmenter: Unicode alphanumeric or Latin-1 supplement / extended (À-ɏ).
#[must_use]
pub fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ('\u{00C0}'..='\u{024F}').contains(&ch)
}

/// Words as `[A-Za-z0-9À-ɏ]+(?:['’][A-Za-z]+)*`.
#[must_use]
pub fn words(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0_usize;
    while i < chars.len() {
        let Some(&ch) = chars.get(i) else { break };
        if !is_word_char(ch) {
            i += 1;
            continue;
        }
        let mut word = String::new();
        while let Some(&c) = chars.get(i) {
            let apostrophe =
                (c == '\'' || c == '’') && matches!(chars.get(i + 1), Some(n) if n.is_ascii_alphabetic());
            if is_word_char(c) || apostrophe {
                word.push(c);
                i += 1;
            } else {
                break;
            }
        }
        out.push(word);
    }
    out
}

fn is_abbrev(chars: &[char], dot_pos: usize) -> bool {
    let mut j = dot_pos;
    while j > 0 {
        let Some(&prev) = chars.get(j - 1) else { break };
        if prev.is_whitespace() || matches!(prev, '(' | '"' | '\'' | '“') {
            break;
        }
        j -= 1;
    }
    let tok: String = chars
        .get(j..dot_pos)
        .map_or_else(String::new, |s| s.iter().collect());
    let tok = tok.to_lowercase();
    let tok = tok.trim_end_matches('.');
    if tok.is_empty() {
        return false;
    }
    if ABBREV.contains(&tok) {
        return true;
    }
    let single_letter = tok.chars().count() == 1 && tok.chars().all(char::is_alphabetic);
    // (?:[a-z]\.)+[a-z] : "u.s", "e.g", "ph.d"
    let parts: Vec<&str> = tok.split('.').collect();
    let dotted = parts.len() >= 2
        && parts
            .iter()
            .all(|p| p.chars().count() == 1 && p.chars().all(|c| c.is_ascii_lowercase()));
    single_letter || dotted
}

fn next_starts_sentence(chars: &[char], from: usize) -> bool {
    let mut k = from;
    while let Some(&c) = chars.get(k) {
        if matches!(c, '"' | '\'' | '“' | '‘' | '(' | '[') {
            k += 1;
        } else {
            break;
        }
    }
    chars.get(k).is_some_and(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || is_word_char(*c))
}

/// Split one line `chars[a..b]` into trimmed sentence spans (absolute offsets).
#[allow(clippy::many_single_char_names)]
fn split_line(chars: &[char], a: usize, b: usize) -> Vec<(usize, usize)> {
    let line: Vec<char> = chars.get(a..b).map_or_else(Vec::new, <[char]>::to_vec);
    let len = line.len();
    let mut cuts: Vec<(usize, usize)> = Vec::new();
    let mut s = 0_usize;
    let mut i = 0_usize;
    while i < len {
        let Some(&c) = line.get(i) else { break };
        if !matches!(c, '.' | '!' | '?' | '…') {
            i += 1;
            continue;
        }
        let mut j = i;
        while matches!(line.get(j), Some('.' | '!' | '?' | '…')) {
            j += 1;
        }
        // optional closing quotes / brackets
        let mut end = j;
        while matches!(line.get(end), Some('"' | '\'' | '”' | '’' | ')' | ']')) {
            end += 1;
        }
        let mut nxt = end;
        while matches!(line.get(nxt), Some(ch) if ch.is_whitespace()) {
            nxt += 1;
        }
        if nxt > end
            && nxt < len
            && next_starts_sentence(&line, nxt)
            && !(j == i + 1
                && c == '.'
                && is_abbrev(&line, i))
        {
            cuts.push((s, end));
            s = nxt;
        }
        i = j.max(i + 1);
    }
    cuts.push((s, len));
    let mut out = Vec::new();
    for (mut x, mut y) in cuts {
        while x < y && line.get(x).is_some_and(|c| c.is_whitespace()) {
            x += 1;
        }
        while y > x && line.get(y - 1).is_some_and(|c| c.is_whitespace()) {
            y -= 1;
        }
        if y > x {
            out.push((a + x, a + y));
        }
    }
    out
}

/// Paragraph spans: blank-line separated, or every non-empty line when there is no blank line.
#[must_use]
#[allow(clippy::many_single_char_names)]
pub fn paragraphs(text: &str) -> Vec<Span> {
    let chars: Vec<char> = text.chars().collect();
    let has_blank = (0..chars.len()).any(|i| {
        chars.get(i) == Some(&'\n')
            && {
                let mut k = i + 1;
                while matches!(chars.get(k), Some(' ' | '\t')) {
                    k += 1;
                }
                chars.get(k) == Some(&'\n')
            }
    });
    let mut parts: Vec<(usize, usize)> = Vec::new();
    let mut start: Option<usize> = None;
    let mut i = 0_usize;
    while i < chars.len() {
        let c = chars.get(i).copied().unwrap_or('\0');
        if c == '\n' {
            let mut k = i + 1;
            while matches!(chars.get(k), Some(' ' | '\t')) {
                k += 1;
            }
            let blank = has_blank && chars.get(k) == Some(&'\n');
            if !has_blank || blank {
                if let Some(s) = start.take() {
                    parts.push((s, i));
                }
                i = if blank { k + 1 } else { i + 1 };
                continue;
            }
        }
        if start.is_none() {
            start = Some(i);
        }
        i += 1;
    }
    if let Some(s) = start {
        parts.push((s, chars.len()));
    }
    let mut out = Vec::new();
    for (mut a, mut b) in parts {
        while a < b && chars.get(a).is_some_and(|c| c.is_whitespace()) {
            a += 1;
        }
        while b > a && chars.get(b - 1).is_some_and(|c| c.is_whitespace()) {
            b -= 1;
        }
        if b > a {
            let body: String = chars.get(a..b).map_or_else(String::new, |s| s.iter().collect());
            let idx = out.len();
            out.push(Span { start: a, end: b, text: body, paragraph: idx });
        }
    }
    out
}

/// Sentence spans with their paragraph index. Punctuation-only fragments join the previous sentence.
#[must_use]
pub fn sentences(text: &str, paras: Option<&[Span]>) -> Vec<Span> {
    let chars: Vec<char> = text.chars().collect();
    let owned: Vec<Span>;
    let paras = if let Some(p) = paras {
        p
    } else {
        owned = paragraphs(text);
        &owned
    };
    let mut out: Vec<Span> = Vec::new();
    for p in paras {
        let block: String = chars.get(p.start..p.end).map_or_else(String::new, |s| s.iter().collect());
        let mut pos = p.start;
        for line in block.split('\n') {
            let a = pos;
            let b = pos + line.chars().count();
            pos = b + 1;
            for (x, y) in split_line(&chars, a, b) {
                let frag: String = chars.get(x..y).map_or_else(String::new, |s| s.iter().collect());
                if let Some(last) = out.last_mut()
                    && last.paragraph == p.paragraph
                    && words(&frag).is_empty()
                {
                    last.end = y;
                    last.text = chars.get(last.start..y).map_or_else(String::new, |s| s.iter().collect());
                    continue;
                }
                out.push(Span { start: x, end: y, text: frag, paragraph: p.paragraph });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(spans: &[Span]) -> Vec<&str> {
        spans.iter().map(|s| s.text.as_str()).collect()
    }

    #[test]
    fn paragraphs_split_on_blank_lines_and_keep_offsets() {
        let text = "One.\n\nTwo here.\n\n\nThree.";
        let p = paragraphs(text);
        assert_eq!(texts(&p), vec!["One.", "Two here.", "Three."]);
        for sp in &p {
            let slice: String = text.chars().skip(sp.start).take(sp.end - sp.start).collect();
            assert_eq!(slice, sp.text);
        }
    }

    #[test]
    fn without_a_blank_line_every_line_is_a_paragraph() {
        let text = "Line one.\nLine two.\n";
        let p = paragraphs(text);
        assert_eq!(texts(&p), vec!["Line one.", "Line two."]);
    }

    #[test]
    fn sentences_split_after_terminal_punctuation_and_keep_offsets() {
        let text = "The cat sat. The dog ran! Did it? Yes.";
        let s = sentences(text, None);
        assert_eq!(texts(&s), vec!["The cat sat.", "The dog ran!", "Did it?", "Yes."]);
        for sp in &s {
            let slice: String = text.chars().skip(sp.start).take(sp.end - sp.start).collect();
            assert_eq!(slice, sp.text);
        }
    }

    #[test]
    fn abbreviations_and_decimals_do_not_end_a_sentence() {
        let text = "Dr. Smith paid 3.5 dollars. He left.";
        let s = sentences(text, None);
        assert_eq!(texts(&s), vec!["Dr. Smith paid 3.5 dollars.", "He left."]);
    }

    #[test]
    fn initials_do_not_end_a_sentence() {
        let s = sentences("J. Smith wrote it. Then left.", None);
        assert_eq!(texts(&s), vec!["J. Smith wrote it.", "Then left."]);
    }

    #[test]
    fn quotes_after_a_period_keep_the_sentence_together_like_python() {
        let s = sentences("He said yes. \"\" Next one.", None);
        assert_eq!(texts(&s), vec!["He said yes. \"\" Next one."]);
    }

    #[test]
    fn words_match_the_regex_shape() {
        assert_eq!(words("Hello, world! It's 12th time."), vec!["Hello", "world", "It's", "12th", "time"]);
    }
}
