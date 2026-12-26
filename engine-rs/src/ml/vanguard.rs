//! The Vanguard detector on ONNX Runtime (`ort`) with the Hugging Face tokenizer, ported from the ONNX
//! path of `litmus_engine/model.py`: `[CLS] + tokens[:1022] + [SEP]`, one inference at a time, the raw
//! logit is the answer (sigmoid = P(AI)). Inference is synchronous and CPU bound: callers run
//! [`Vanguard::score_logits`] which moves the work to a blocking thread (`tokio::task::spawn_blocking`).

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use ort::environment::{Environment, init};
use ort::session::Session;
use ort::value::Tensor;
use tokenizers::{EncodeOptions, Override, Tokenizer};

use crate::error::EngineError;

/// The loaded ONNX session and tokenizer.
pub struct Vanguard {
    _env: Environment,
    session: Mutex<Session>,
    tokenizer: Tokenizer,
    cls: u32,
    sep: u32,
    max_len: usize,
    load_seconds: f64,
}

impl std::fmt::Debug for Vanguard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Vanguard")
            .field("max_len", &self.max_len)
            .field("load_seconds", &self.load_seconds)
            .finish_non_exhaustive()
    }
}

fn model_err(err: impl std::fmt::Display) -> EngineError {
    EngineError::new(503, "model_unavailable", format!("The detection model could not be loaded: {err}"))
}

impl Vanguard {
    /// Load `vanguard-int8.onnx` and `tokenizer.json` (call once at startup).
    ///
    /// # Errors
    /// Returns 503 `model_unavailable` when the files are missing, the tokenizer lacks `[CLS]`/`[SEP]`, or
    /// ONNX Runtime refuses the graph.
    pub fn load(onnx: &Path, tokenizer_path: &Path, max_len: usize) -> Result<Self, EngineError> {
        let t0 = Instant::now();
        let env = init().build().map_err(model_err)?;
        let threads = std::env::var("LITMUS_ONNX_THREADS")
            .ok()
            .and_then(|v| v.trim().parse::<usize>().ok())
            .unwrap_or(1)
            .max(1);
        let builder = Session::builder(&env).map_err(model_err)?;
        let mut builder = builder.with_intra_threads(threads).map_err(model_err)?;
        let session = builder.commit_from_file(onnx).map_err(model_err)?;
        let tokenizer = tokenizers::from_file(tokenizer_path).map_err(model_err)?;
        let cls = tokenizer
            .token_to_id("[CLS]")
            .ok_or_else(|| model_err("tokenizer.json has no [CLS] token"))?;
        let sep = tokenizer
            .token_to_id("[SEP]")
            .ok_or_else(|| model_err("tokenizer.json has no [SEP] token"))?;
        Ok(Self {
            _env: env,
            session: Mutex::new(session),
            tokenizer,
            cls,
            sep,
            max_len: max_len.max(3),
            load_seconds: t0.elapsed().as_secs_f64(),
        })
    }

    /// Seconds the load took.
    #[must_use]
    pub fn load_seconds(&self) -> f64 {
        self.load_seconds
    }

    /// Token ids of one text, wrapped as `[CLS] ids[..max-2] [SEP]`.
    fn row(&self, text: &str) -> Result<Vec<i64>, EngineError> {
        // tokenizer.json carries a fixed padding (and truncation) setting; the Python engine turns both off
        // (`no_padding`, `no_truncation`), because it applies its own 1024-token cut on the content ids.
        let mut options = EncodeOptions::no_specials();
        options.padding = Override::Off;
        options.truncation = Override::Off;
        let encodings = self.tokenizer.encode(text, &options).wait().map_err(model_err)?;
        let ids = encodings.first().map_or(&[][..], tokenizers::Encoding::ids);
        let keep = ids.len().min(self.max_len.saturating_sub(2));
        let mut row = Vec::with_capacity(keep + 2);
        row.push(i64::from(self.cls));
        for id in ids.iter().take(keep) {
            row.push(i64::from(*id));
        }
        row.push(i64::from(self.sep));
        Ok(row)
    }

    /// Raw logits for each text, one model pass per text (same as the 8-bit ONNX path of `model.py`;
    /// batching padded texts would change quantized scores). Synchronous: call it from a blocking thread.
    ///
    /// # Errors
    /// Returns 503 `model_unavailable` when the model is busy or inference fails.
    pub fn score_texts(&self, texts: &[String]) -> Result<Vec<f64>, EngineError> {
        let mut out = Vec::with_capacity(texts.len());
        let mut session = self
            .session
            .lock()
            .map_err(|_| EngineError::new(503, "model_unavailable", "The detection model is busy."))?;
        for text in texts {
            let row = self.row(text)?;
            let n = row.len();
            let mask = vec![1_i64; n];
            let ids_t = Tensor::from_array(([1_usize, n], row)).map_err(model_err)?;
            let mask_t = Tensor::from_array(([1_usize, n], mask)).map_err(model_err)?;
            let outputs = session
                .run(ort::inputs!["input_ids" => ids_t, "attention_mask" => mask_t])
                .map_err(model_err)?;
            let logits = outputs
                .get("logits")
                .ok_or_else(|| EngineError::new(503, "model_unavailable", "The detection model returned no logits."))?;
            let (_shape, data) = logits.try_extract_tensor::<f32>().map_err(model_err)?;
            out.push(data.first().copied().map_or(0.0, f64::from));
        }
        Ok(out)
    }

    /// Content token counts (no special tokens, no padding), like `model.count_tokens` in the Python engine.
    ///
    /// # Errors
    /// Returns 503 `model_unavailable` when the tokenizer fails.
    pub fn count_tokens(&self, texts: &[String]) -> Result<Vec<usize>, EngineError> {
        let mut options = EncodeOptions::no_specials();
        options.padding = Override::Off;
        options.truncation = Override::Off;
        let mut out = Vec::with_capacity(texts.len());
        for text in texts {
            let encodings = self.tokenizer.encode(text.as_str(), &options).wait().map_err(model_err)?;
            out.push(encodings.first().map_or(0, |e| e.ids().len()));
        }
        Ok(out)
    }

    /// Raw logits for each text, computed on a blocking thread (`tokio::task::spawn_blocking`).
    ///
    /// # Errors
    /// Returns `model_unavailable` (503) when the model is busy or fails; `internal_error` when the worker
    /// thread is cancelled.
    pub async fn score_logits(self: Arc<Self>, texts: Vec<String>) -> Result<Vec<f64>, EngineError> {
        let handle = tokio::task::spawn_blocking(move || self.score_texts(&texts));
        handle
            .await
            .map_err(|e| EngineError::internal(format!("model worker stopped: {e}")))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn onnx_dir() -> PathBuf {
        std::env::var("LITMUS_ONNX_DIR")
            .map_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../engine/models/onnx"), PathBuf::from)
    }

    #[test]
    fn missing_files_are_a_model_error() {
        let err = Vanguard::load(Path::new("/nonexistent/model.onnx"), Path::new("/nonexistent/tok.json"), 1024)
            .map(|_| ())
            .err();
        let Some(e) = err else { return };
        assert_eq!(e.code, "model_unavailable");
        assert_eq!(e.status.as_u16(), 503);
    }

    /// Real inference parity with the Python 8-bit ONNX path (run with `--ignored --nocapture`).
    /// The AI sentence block below scored 11.84 in the Python engine on 2026-12-26.
    #[tokio::test]
    #[ignore = "loads the 380 MB ONNX model and runs one inference"]
    async fn scores_a_known_text_like_python() {
        let dir = onnx_dir();
        let model = Arc::new(
            Vanguard::load(&dir.join("vanguard-int8.onnx"), &dir.join("tokenizer.json"), 1024).expect("model loads"),
        );
        let text = "In today's fast-paced digital landscape, it is crucial to leverage cutting-edge technologies to foster innovation and drive seamless transformation across multifaceted organizations.".to_owned();
        let logits = model.score_logits(vec![text]).await.expect("scores");
        assert_eq!(logits.len(), 1);
        let v = logits.first().copied().unwrap_or(0.0);
        assert!((v - 11.84).abs() < 0.5, "logit {v} differs from the Python engine (11.84)");
    }
}
