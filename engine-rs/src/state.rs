//! Shared process state: loaded once inside `Arc<AppState>` at startup.

use std::sync::{Arc, OnceLock};
use std::time::Instant;

use serde_json::{Value, json};

use crate::algo::vocab::AiVocab;
use crate::config::{Config, VERSION};
use crate::error::EngineError;
use crate::llm::LlmClient;
use crate::ml::calibration::Calibration;
use crate::ml::models::{Combiner, SentenceModel};
use crate::ml::vanguard::Vanguard;

/// Everything the handlers share.
#[derive(Debug)]
pub struct AppState {
    /// Environment configuration.
    pub config: Config,
    /// Document calibration (isotonic points + thresholds).
    pub calibration: Calibration,
    /// Sentence / mixed logistic models, when the file exists.
    pub sentence_model: Option<SentenceModel>,
    /// Boosted-tree combiner, when the file exists.
    pub combiner: Option<Combiner>,
    /// AI vocabulary matcher.
    pub vocab: AiVocab,
    /// Example texts answer of `GET /v1/examples`.
    pub examples: Value,
    /// Answer body of `GET /v1/calibration` (the JSON file plus sentence level info).
    pub calibration_info: Value,
    /// Process start, for `uptime_seconds`.
    pub started: Instant,
    /// LLM client for the humanizer and writing features.
    pub llm: LlmClient,
    /// Vanguard ONNX session, loaded once per process when the model files exist.
    pub vanguard: Option<Arc<Vanguard>>,
    /// Router keys loaded in this build (reported by `/v1/health`).
    pub features_loaded: Vec<Value>,
    /// Router keys that failed to load.
    pub features_broken: Vec<Value>,
}

/// One ONNX session per process, even when several `AppState`s are built (tests).
static VANGUARD: OnceLock<Option<Arc<Vanguard>>> = OnceLock::new();

fn load_vanguard(config: &Config) -> Option<Arc<Vanguard>> {
    VANGUARD
        .get_or_init(|| {
            let onnx = config.onnx_file("vanguard-int8.onnx");
            let tokenizer = config.onnx_file("tokenizer.json");
            if !onnx.exists() || !tokenizer.exists() {
                return None;
            }
            Vanguard::load(&onnx, &tokenizer, config.max_model_tokens).map(Arc::new).ok()
        })
        .clone()
}

fn read_json(path: &std::path::Path) -> Result<Value, EngineError> {
    let raw = std::fs::read_to_string(path).map_err(|e| EngineError::internal(format!("{}: {e}", path.display())))?;
    serde_json::from_str(&raw).map_err(|e| EngineError::internal(format!("{}: {e}", path.display())))
}

impl AppState {
    /// Load every data file once. Missing optional files (sentence model, combiner) are fine; a
    /// missing calibration or vocabulary file is a startup error.
    ///
    /// # Errors
    /// Returns 500 `internal_error` when the calibration or vocabulary file is missing or invalid.
    pub fn load(config: Config) -> Result<Arc<Self>, EngineError> {
        let calibration = Calibration::load(&config.data_file("calibration-int8.json"))?;
        let sentence_model = std::fs::read_to_string(config.data_file("sentence_model.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok());
        let combiner = std::fs::read_to_string(config.data_file("combiner.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok());
        let vocab = AiVocab::load(&config.data_file("ai_vocab.json"))?;
        let examples = build_examples(&read_json(&config.data_file("examples.json"))?);
        let calibration_info = build_calibration_info(&config);
        let llm = LlmClient::new(config.llm.clone());
        let vanguard = load_vanguard(&config);
        Ok(Arc::new(Self {
            config,
            calibration,
            sentence_model,
            combiner,
            vocab,
            examples,
            calibration_info,
            started: Instant::now(),
            llm,
            vanguard,
            // Filled by the build as routers land; health reports the truth for this binary.
            features_loaded: Vec::new(),
            features_broken: Vec::new(),
        }))
    }

    /// The `model` block of `/v1/health` (`model.status()` in `model.py`).
    #[must_use]
    pub fn model_status(&self) -> Value {
        let cpus = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        let (loaded, load_seconds) = match &self.vanguard {
            Some(v) => (true, json!((v.load_seconds() * 100.0).round() / 100.0)),
            None => (false, Value::Null),
        };
        json!({
            "loaded": loaded,
            "device": if loaded { json!("cpu (onnx, 8-bit)") } else { Value::Null },
            "repo": self.config.model_repo,
            "backend": "onnx",
            "cpus": cpus,
            "cpus_usable": cpus,
            "threads": self.vanguard.as_ref().map_or(Value::Null, |_| json!(1)),
            "load_seconds": load_seconds,
            "error": if loaded { Value::Null } else { json!("model files not found") },
        })
    }

    /// The whole `/v1/health` body, matching `main.health()` key for key.
    #[must_use]
    pub fn health(&self) -> Value {
        let uptime = self.started.elapsed().as_secs_f64();
        let rounded = (uptime * 10.0).round() / 10.0;
        json!({
            "ok": true,
            "version": VERSION,
            "model": self.model_status(),
            "uptime_seconds": rounded,
            "limits": {
                "min_chars": self.config.min_chars,
                "min_words": self.config.min_words,
                "max_chars": self.config.max_chars,
                "max_batch": self.config.max_batch,
                "max_upload_bytes": self.config.max_upload_bytes,
                "file_types": ["docx", "markdown", "md", "pdf", "text", "txt"],
            },
            "features": {
                "loaded": self.features_loaded,
                "broken": self.features_broken,
            },
        })
    }
}

fn build_examples(data: &Value) -> Value {
    let keys = ["key", "label", "kind", "text", "words", "source"];
    let items: Vec<Value> = data.get("examples").and_then(Value::as_array).map_or_else(Vec::new, |arr| {
        arr.iter()
            .map(|e| {
                let mut obj = serde_json::Map::new();
                for k in keys {
                    if let Some(v) = e.get(k) {
                        obj.insert(k.to_owned(), v.clone());
                    }
                }
                Value::Object(obj)
            })
            .collect()
    });
    json!({"examples": items})
}

fn build_calibration_info(config: &Config) -> Value {
    let Ok(cal) = read_json(&config.data_file("calibration-int8.json")) else {
        return json!({});
    };
    let mut out = serde_json::Map::new();
    for k in ["model", "source", "holdout", "method", "thresholds", "benchmark_rates", "bins"] {
        if let Some(v) = cal.get(k) {
            out.insert(k.to_owned(), v.clone());
        }
    }
    if let Ok(ev) = read_json(&config.data_file("sentence_eval.json")) {
        out.insert(
            "sentence_level".to_owned(),
            json!({"chosen": ev.get("chosen"), "end_to_end_test": ev.get("end_to_end_test")}),
        );
    }
    Value::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_loads_the_real_data_files() {
        let cfg = Config::from_env();
        let state = AppState::load(cfg).expect("state loads");
        assert_eq!(state.calibration.points.len(), 41);
        assert_eq!(state.vocab.len(), 154);
        assert!(state.examples.get("examples").is_some());
        let h = state.health();
        assert_eq!(h["ok"], json!(true));
        assert_eq!(h["version"], json!(VERSION));
        assert_eq!(h["limits"]["max_upload_bytes"], json!(15 * 1024 * 1024));
        assert_eq!(h["limits"]["file_types"], json!(["docx", "markdown", "md", "pdf", "text", "txt"]));
        assert!(h["features"]["loaded"].is_array() && h["features"]["broken"].is_array());
        assert!(h["model"]["repo"].is_string());
    }
}
