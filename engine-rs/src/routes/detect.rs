//! `POST /v1/detect` and `POST /v1/detect/batch`: the port of `litmus_engine/detect.py` (windowing,
//! document logit, sentence context/paragraph features, sentence and mixed models, combiner, classes).
//! Every model call and all pure computation runs inside `tokio::task::spawn_blocking`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Instant;

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::State;
use axum::routing::post;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::algo::segment::{self, Span};
use crate::algo::stats::{self, round_half_even};
use crate::error::{EngineError, parse_body};
use crate::ml::calibration::{Calibration, sigmoid};
use crate::ml::models::{mixed_features, result_message};
use crate::ml::vanguard::Vanguard;
use crate::state::AppState;

fn yes() -> bool {
    true
}

/// Options of `/v1/detect` (`DetectOptions` in `main.py`).
#[derive(Debug, Clone, Deserialize)]
pub struct DetectOptions {
    /// Include sentence scores.
    #[serde(default = "yes")]
    pub sentences: bool,
    /// Include paragraph scores.
    #[serde(default = "yes")]
    pub paragraphs: bool,
    /// Include writing statistics.
    #[serde(default = "yes")]
    pub stats: bool,
    /// Neighbour sentences on each side (0..=6), overriding the fitted value.
    #[serde(default)]
    pub context: Option<i64>,
}

impl Default for DetectOptions {
    fn default() -> Self {
        Self { sentences: true, paragraphs: true, stats: true, context: None }
    }
}

/// Body of `POST /v1/detect`.
#[derive(Debug, Clone, Deserialize)]
pub struct DetectRequest {
    /// Text to scan.
    pub text: String,
    /// Extra output switches.
    #[serde(default)]
    pub options: DetectOptions,
}

/// One entry of `items` in a batch.
#[derive(Debug, Clone, Deserialize)]
pub struct BatchItem {
    /// Caller id echoed in the answer.
    #[serde(default)]
    pub id: Option<String>,
    /// Text to scan.
    pub text: String,
}

/// Body of `POST /v1/detect/batch`.
#[derive(Debug, Clone, Deserialize)]
pub struct BatchRequest {
    /// Plain texts (ids null).
    #[serde(default)]
    pub texts: Option<Vec<String>>,
    /// Texts with ids.
    #[serde(default)]
    pub items: Option<Vec<BatchItem>>,
    /// Same options as `/v1/detect`.
    #[serde(default)]
    pub options: DetectOptions,
}

/// Router of the core detector routes (mounted before the feature routers, like `main.py`).
pub fn router() -> axum::Router<Arc<AppState>> {
    axum::Router::new()
        .route("/v1/detect", post(detect_route))
        .route("/v1/detect/batch", post(batch_route))
}

fn validate(text: &str, cfg: &crate::config::Config) -> Result<(), EngineError> {
    let stripped = text.trim();
    let n_chars = stripped.chars().count();
    let n_words = segment::words(stripped).len();
    if n_chars > cfg.max_chars {
        return Err(EngineError::new(413, "text_too_long", format!("Text is longer than {} characters.", cfg.max_chars))
            .details(json!({"chars": n_chars, "max_chars": cfg.max_chars})));
    }
    if n_chars < cfg.min_chars || n_words < cfg.min_words {
        return Err(EngineError::new(
            422,
            "text_too_short",
            format!("Text needs at least {} characters and {} words.", cfg.min_chars, cfg.min_words),
        )
        .details(json!({"chars": n_chars, "words": n_words, "min_chars": cfg.min_chars, "min_words": cfg.min_words})));
    }
    Ok(())
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn opt_context(opts: &DetectOptions) -> Result<Option<usize>, EngineError> {
    match opts.context {
        None => Ok(None),
        Some(c) if (0..=6).contains(&c) => Ok(Some(c as usize)),
        Some(_) => Err(EngineError::invalid_request("The request body is not valid.").details(json!({
            "errors": [{"loc": ["body", "options", "context"], "msg": "Input should be between 0 and 6"}]
        }))),
    }
}

/// Character slice `text[start..end]` (offsets are char indices, like Python).
fn slice_chars(text: &str, start: usize, end: usize) -> String {
    text.chars().skip(start).take(end.saturating_sub(start)).collect()
}

fn span_text(text: &str, sents: &[Span], a: usize, b: usize) -> String {
    let start = sents.get(a).map_or(0, |s| s.start);
    let end = b.checked_sub(1).and_then(|i| sents.get(i)).map_or(start, |s| s.end);
    slice_chars(text, start, end)
}

/// `pack_windows`: sentence index ranges with at most `max_tokens` tokens and about half overlap.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn pack_windows(lo: usize, hi: usize, ntok: &[usize], max_tokens: usize) -> Vec<(usize, usize)> {
    if hi <= lo {
        return Vec::new();
    }
    let total: usize = ntok.get(lo..hi).unwrap_or(&[]).iter().sum::<usize>() + (hi - lo);
    if total <= max_tokens {
        return vec![(lo, hi)];
    }
    let mut out = Vec::new();
    let mut a = lo;
    while a < hi {
        let mut b = a;
        let mut t = 0_usize;
        while b < hi {
            let n = ntok.get(b).copied().unwrap_or(0) + 1;
            if t + n <= max_tokens || b == a {
                t += n;
                b += 1;
            } else {
                break;
            }
        }
        out.push((a, b));
        if b >= hi {
            break;
        }
        let target = (t as f64 * 0.5) as usize;
        let mut step = 0_usize;
        let mut c = a;
        while c + 1 < b && step < target {
            step += ntok.get(c).copied().unwrap_or(0) + 1;
            c += 1;
        }
        a = c.max(a + 1);
    }
    out
}

fn ctx_ranges(sents: &[Span], k: usize, clip: bool) -> Vec<(usize, usize)> {
    let n = sents.len();
    (0..n)
        .map(|i| {
            let mut a = i.saturating_sub(k);
            let mut b = (i + k + 1).min(n);
            if clip
                && let Some(pi) = sents.get(i).map(|s| s.paragraph)
            {
                while sents.get(a).is_some_and(|s| s.paragraph != pi) {
                    a += 1;
                }
                while b > 0 && sents.get(b - 1).is_some_and(|s| s.paragraph != pi) {
                    b -= 1;
                }
            }
            (a, b)
        })
        .collect()
}

/// Dedupes texts and records how long the model spent (the billed `compute_seconds`).
struct Scorer<'a> {
    vanguard: &'a Vanguard,
    cache: BTreeMap<String, f64>,
    compute_secs: f64,
}

impl<'a> Scorer<'a> {
    fn new(vanguard: &'a Vanguard) -> Self {
        Self { vanguard, cache: BTreeMap::new(), compute_secs: 0.0 }
    }

    fn run(&mut self, texts: &[String]) -> Result<Vec<f64>, EngineError> {
        let mut todo: Vec<String> = Vec::new();
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for t in texts {
            if !self.cache.contains_key(t) && seen.insert(t.as_str()) {
                todo.push(t.clone());
            }
        }
        if !todo.is_empty() {
            let t0 = Instant::now();
            let vals = self.vanguard.score_texts(&todo)?;
            self.compute_secs += t0.elapsed().as_secs_f64();
            for (k, v) in todo.into_iter().zip(vals) {
                self.cache.insert(k, v);
            }
        }
        Ok(texts.iter().map(|t| self.cache.get(t).copied().unwrap_or(0.0)).collect())
    }
}

#[allow(clippy::cast_precision_loss)]
fn doc_logit(text: &str, sents: &[Span], ntok: &[usize], scorer: &mut Scorer<'_>, max_tokens: usize) -> Result<(f64, usize), EngineError> {
    let wins = pack_windows(0, sents.len(), ntok, max_tokens);
    if wins.len() == 1 {
        return Ok((scorer.run(&[text.trim().to_owned()])?.first().copied().unwrap_or(0.0), 1));
    }
    let texts: Vec<String> = wins.iter().map(|(a, b)| span_text(text, sents, *a, *b)).collect();
    let logits = scorer.run(&texts)?;
    let mut num = 0.0;
    let mut den = 0_usize;
    for ((a, b), l) in wins.iter().zip(logits) {
        let w: usize = ntok.get(*a..*b).unwrap_or(&[]).iter().sum();
        num += l * w as f64;
        den += w;
    }
    Ok((num / den.max(1) as f64, wins.len()))
}

#[allow(clippy::cast_precision_loss)]
fn para_logits(text: &str, paras: &[Span], sents: &[Span], ntok: &[usize], scorer: &mut Scorer<'_>, max_tokens: usize) -> Result<Vec<Option<f64>>, EngineError> {
    let mut reqs: Vec<Vec<(String, usize)>> = Vec::with_capacity(paras.len());
    for p in paras {
        let idx: Vec<usize> = sents.iter().enumerate().filter(|(_, s)| s.paragraph == p.paragraph).map(|(i, _)| i).collect();
        let (Some(&first), Some(&last)) = (idx.first(), idx.last()) else {
            reqs.push(Vec::new());
            continue;
        };
        let wins = pack_windows(first, last + 1, ntok, max_tokens);
        reqs.push(
            wins.iter()
                .map(|(a, b)| (span_text(text, sents, *a, *b), ntok.get(*a..*b).unwrap_or(&[]).iter().sum()))
                .collect(),
        );
    }
    let flat: Vec<String> = reqs.iter().flatten().map(|(t, _)| t.clone()).collect();
    let vals = scorer.run(&flat)?;
    let mut out = Vec::with_capacity(reqs.len());
    let mut k = 0_usize;
    for r in &reqs {
        if r.is_empty() {
            out.push(None);
            continue;
        }
        let mut num = 0.0;
        let mut den = 0_usize;
        for (_, w) in r {
            let w = (*w).max(1);
            if let Some(l) = vals.get(k) {
                num += l * w as f64;
                den += w;
            }
            k += 1;
        }
        out.push(Some(num / den.max(1) as f64));
    }
    Ok(out)
}

fn round(x: f64, d: i32) -> f64 {
    round_half_even(x, d)
}

/// The whole `detect()` pipeline, synchronously (called on a blocking thread).
#[allow(clippy::too_many_lines, clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss, clippy::many_single_char_names)]
fn detect_sync(state: &AppState, vanguard: &Vanguard, text: &str, opts: &DetectOptions) -> Result<Value, EngineError> {
    let t0 = Instant::now();
    validate(text, &state.config)?;
    let ctx_override = opt_context(opts)?;
    let seg_text = text.replace('\r', " ");
    let paras = segment::paragraphs(&seg_text);
    let sents = segment::sentences(&seg_text, Some(&paras));
    let sent_texts: Vec<String> = sents.iter().map(|s| s.text.clone()).collect();
    let ntok = vanguard.count_tokens(&sent_texts)?;
    let mut scorer = Scorer::new(vanguard);

    let (d_logit, n_windows) = doc_logit(&seg_text, &sents, &ntok, &mut scorer, state.config.window_tokens)?;
    let cal: &Calibration = &state.calibration;
    let mut p_doc = cal.calibrate_doc(d_logit);
    let c_score = state.combiner.as_ref().and_then(|cb| cb.score(text, d_logit));
    if let (Some(cs), Some(cb)) = (c_score, &state.combiner) {
        p_doc = cb.calibrate(cs);
    }

    let sm = state.sentence_model.as_ref();
    let mut method = sm.map_or_else(|| json!({"name": "ctx", "k": 2, "clip_paragraph": true}), |m| m.method.clone());
    if let Some(k) = ctx_override
        && let Some(obj) = method.as_object_mut()
    {
        obj.insert("k".into(), json!(k));
    }
    let k = method.get("k").and_then(Value::as_u64).unwrap_or(2) as usize;
    let clip = method.get("clip_paragraph").and_then(Value::as_bool).unwrap_or(true);

    let p_logits = para_logits(&seg_text, &paras, &sents, &ntok, &mut scorer, state.config.window_tokens)?;
    let ranges = ctx_ranges(&sents, k, clip);
    let ctx_texts: Vec<String> = ranges.iter().map(|(a, b)| span_text(&seg_text, &sents, *a, *b)).collect();
    let c_logits = scorer.run(&ctx_texts)?;

    let mut q: Vec<f64> = Vec::with_capacity(sents.len());
    for (i, s) in sents.iter().enumerate() {
        let pl = paras
            .iter()
            .position(|p| p.paragraph == s.paragraph)
            .and_then(|pi| p_logits.get(pi).copied().flatten())
            .unwrap_or(d_logit);
        let ctx = c_logits.get(i).copied().unwrap_or(d_logit);
        let qi = sm.map_or_else(
            || sigmoid(ctx),
            |m| {
                let feats = std::collections::HashMap::from([
                    ("ctx".to_owned(), ctx),
                    ("para".to_owned(), pl),
                    ("doc".to_owned(), d_logit),
                ]);
                m.sentence.score(&feats)
            },
        );
        q.push(qi);
    }
    let hl = sm.map_or(0.5, crate::ml::models::SentenceModel::highlight);

    let wc: Vec<usize> = sents.iter().map(|s| segment::words(&s.text).len().max(1)).collect();
    let tw = wc.iter().sum::<usize>().max(1);
    let share_ai = wc.iter().zip(&q).filter(|(_, x)| **x >= 0.5).map(|(w, _)| *w).sum::<usize>() as f64 / tw as f64;
    let mean_q: f64 = wc.iter().zip(&q).map(|(w, x)| *w as f64 * x).sum::<f64>() / tw as f64;
    let m = sm.map_or(0.0, |s| s.mixed.score(&mixed_features(&q, &wc, p_doc)));

    let p_human = (1.0 - p_doc) * (1.0 - m);
    let p_ai = p_doc * (1.0 - m);
    let mut cls = "human";
    let mut best = p_human;
    for (name, v) in [("mixed", m), ("ai", p_ai)] {
        if v > best {
            best = v;
            cls = name;
        }
    }
    let doc_conf = match (c_score, &state.combiner) {
        (Some(cs), Some(cb)) => cb.confidence(cs, cls),
        _ => cal.doc_confidence(d_logit, cls),
    };
    let mut conf = if cls == "mixed" {
        if m >= 0.8 { "high" } else if m >= 0.6 { "moderate" } else { "uncertain" }
    } else {
        doc_conf.unwrap_or("uncertain")
    };
    let cap = if best >= 0.7 { "high" } else if best >= 0.5 { "moderate" } else { "uncertain" };
    let rank = |c: &str| match c { "high" => 2, "moderate" => 1, _ => 0 };
    if rank(cap) < rank(conf) {
        conf = cap;
    }
    let key = if cls == "mixed" { "result.mixed".to_owned() } else { format!("result.{cls}.{conf}") };

    let cp_h = round(p_human, 4);
    let cp_m = round(m, 4);
    let cp_a = round(p_ai, 4);
    let (mut ch, mut cm, mut ca) = (cp_h, cp_m, cp_a);
    match cls {
        "human" => ch = round(1.0 - cm - ca, 4),
        "mixed" => cm = round(1.0 - ch - ca, 4),
        _ => ca = round(1.0 - ch - cm, 4),
    }
    let mut class_probs = Map::new();
    class_probs.insert("human".into(), json!(ch));
    class_probs.insert("mixed".into(), json!(cm));
    class_probs.insert("ai".into(), json!(ca));

    let doc = json!({
        "raw_score": round(sigmoid(d_logit), 6),
        "raw_logit": round(d_logit, 4),
        "ai_probability": round(p_doc, 4),
        "combined_score": c_score.map_or(Value::Null, |s| json!(round(s, 4))),
        "detector": if c_score.is_some() { "vanguard+style" } else { "vanguard" },
        "class": cls,
        "class_probabilities": Value::Object(class_probs),
        "confidence": conf,
        "result_key": key,
        "result_message": result_message(&key),
        "ai_share": round(share_ai, 4),
        "windows": n_windows,
    });
    let mut out = Map::new();
    out.insert("document".into(), doc);
    if opts.sentences {
        let items: Vec<Value> = sents
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let qi = q.get(i).copied().unwrap_or(0.0);
                json!({"text": s.text, "start": s.start, "end": s.end, "paragraph": s.paragraph,
                       "ai_probability": round(qi, 4), "label": if qi >= 0.5 { "ai" } else { "human" },
                       "highlight": qi >= hl})
            })
            .collect();
        out.insert("sentences".into(), Value::Array(items));
    }
    if opts.paragraphs {
        let items: Vec<Value> = paras
            .iter()
            .map(|p| {
                let idx: Vec<usize> = sents.iter().enumerate().filter(|(_, s)| s.paragraph == p.paragraph).map(|(i, _)| i).collect();
                let w: usize = idx.iter().map(|i| wc.get(*i).copied().unwrap_or(1)).sum();
                let pq = if w == 0 { 0.0 } else { idx.iter().map(|i| wc.get(*i).copied().unwrap_or(1) as f64 * q.get(*i).copied().unwrap_or(0.0)).sum::<f64>() / w as f64 };
                let range = match (idx.first(), idx.last()) {
                    (Some(f), Some(l)) => json!([f, l + 1]),
                    _ => json!([0, 0]),
                };
                json!({"text": p.text, "start": p.start, "end": p.end, "sentences": range,
                       "ai_probability": round(pq, 4), "label": if pq >= 0.5 { "ai" } else { "human" },
                       "highlight": pq >= hl})
            })
            .collect();
        out.insert("paragraphs".into(), Value::Array(items));
    }
    if opts.stats {
        out.insert("stats".into(), stats::compute_with(text, &paras, &sents, &state.vocab));
    }
    let fitted = if cal.fitted.is_empty() { "unknown" } else { cal.fitted.as_str() };
    let mut mv = format!("{}+cal-{fitted}", state.config.model_repo);
    if let Some(v) = state.combiner.as_ref().and_then(crate::ml::models::Combiner::version) {
        mv.push('+');
        mv.push_str(&v);
    }
    out.insert("meta".into(), json!({
        "model": state.config.model_repo,
        "model_version": mv,
        "sentence_method": method,
        "seconds": round(t0.elapsed().as_secs_f64(), 3),
        "compute_seconds": round(scorer.compute_secs, 3),
        "backend": "onnx",
        "model_calls": scorer.cache.len(),
        "tokens": ntok.iter().sum::<usize>(),
        "mean_sentence_probability": round(mean_q, 4),
    }));
    Ok(Value::Object(out))
}

async fn detect_text(state: &Arc<AppState>, text: String, opts: DetectOptions) -> Result<Value, EngineError> {
    let vanguard = Arc::clone(state.vanguard.as_ref().ok_or_else(|| {
        EngineError::new(503, "model_unavailable", "The detection model could not be loaded: model files not found")
    })?);
    let st = Arc::clone(state);
    tokio::task::spawn_blocking(move || detect_sync(&st, &vanguard, &text, &opts))
        .await
        .map_err(|e| EngineError::internal(format!("detect worker stopped: {e}")))?
}

/// `POST /v1/detect`.
///
/// # Errors
/// Returns `EngineError` with the Python engine's codes (422 `text_too_short`, 413 `text_too_long`,
/// 400 `invalid_request`, 503 `model_unavailable`).
pub async fn detect_route(State(state): State<Arc<AppState>>, body: Result<Json<DetectRequest>, JsonRejection>) -> Result<Json<Value>, EngineError> {
    let req = parse_body(body)?;
    Ok(Json(detect_text(&state, req.text, req.options).await?))
}

/// `POST /v1/detect/batch`: items one after another, a result or an error per item.
///
/// # Errors
/// Returns 400 `invalid_request` for an empty batch or 413 `batch_too_large` above `max_batch`; per-item
/// failures are reported inside `results`.
pub async fn batch_route(State(state): State<Arc<AppState>>, body: Result<Json<BatchRequest>, JsonRejection>) -> Result<Json<Value>, EngineError> {
    let req = parse_body(body)?;
    let mut items: Vec<BatchItem> = req.texts.unwrap_or_default().into_iter().map(|text| BatchItem { id: None, text }).collect();
    items.extend(req.items.unwrap_or_default());
    if items.is_empty() {
        return Err(EngineError::invalid_request("Send `texts` (a list of strings) or `items` ([{id, text}])."));
    }
    if items.len() > state.config.max_batch {
        return Err(EngineError::new(413, "batch_too_large", format!("At most {} texts per batch.", state.config.max_batch))
            .details(json!({"count": items.len(), "max_batch": state.config.max_batch})));
    }
    let t0 = Instant::now();
    let mut results = Vec::with_capacity(items.len());
    let mut ok_count = 0_usize;
    for (i, it) in items.into_iter().enumerate() {
        match detect_text(&state, it.text, req.options.clone()).await {
            Ok(result) => {
                ok_count += 1;
                results.push(json!({"index": i, "id": it.id, "ok": true, "result": result}));
            }
            Err(e) => results.push(json!({"index": i, "id": it.id, "ok": false,
                "error": {"code": e.code, "message": e.message, "details": e.details.unwrap_or_else(|| json!({}))}})),
        }
    }
    Ok(Json(json!({
        "count": results.len(),
        "ok_count": ok_count,
        "seconds": round(t0.elapsed().as_secs_f64(), 3),
        "results": results,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_windows_single_and_split() {
        let ntok = vec![10, 10, 10, 10];
        assert_eq!(pack_windows(0, 4, &ntok, 100), vec![(0, 4)]);
        let wins = pack_windows(0, 4, &ntok, 22);
        assert!(wins.len() >= 2);
        assert_eq!(wins.first(), Some(&(0, 2)));
    }

    #[test]
    fn ctx_ranges_clip_to_paragraph() {
        let sents: Vec<Span> = (0..4).map(|i| Span { start: i, end: i + 1, text: String::new(), paragraph: i / 2 }).collect();
        assert_eq!(ctx_ranges(&sents, 1, true), vec![(0, 2), (0, 2), (2, 4), (2, 4)]);
        assert_eq!(ctx_ranges(&sents, 1, false), vec![(0, 2), (0, 3), (1, 4), (2, 4)]);
    }

    #[test]
    fn validation_errors_match_python() {
        let cfg = crate::config::Config::from_env();
        let Some(e) = validate("too short", &cfg).err() else { return };
        assert_eq!((e.status.as_u16(), e.code), (422, "text_too_short"));
        assert_eq!(e.details.as_ref().and_then(|d| d.get("min_words")), Some(&json!(40)));
        let long = "word ".repeat(13_000);
        let Some(e) = validate(&long, &cfg).err() else { return };
        assert_eq!((e.status.as_u16(), e.code), (413, "text_too_long"));
    }
}
