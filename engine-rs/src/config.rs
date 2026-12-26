//! Runtime configuration, read from the same environment variables as `engine/litmus_engine/config.py`.

use std::env;
use std::path::{Path, PathBuf};

/// Engine version, reported by `/v1/health` and `/`.
pub const VERSION: &str = "0.1.0";

/// Every setting the service uses.
#[derive(Debug, Clone)]
pub struct Config {
    /// Address to listen on (always loopback).
    pub host: String,
    /// Port, default 8787.
    pub port: u16,
    /// Folder with `calibration-int8.json`, `sentence_model.json`, `combiner.json`, `examples.json`, `ai_vocab.json`.
    pub data_dir: PathBuf,
    /// Folder with `vanguard-int8.onnx` and `tokenizer.json`.
    pub onnx_dir: PathBuf,
    /// Repository model name reported in results.
    pub model_repo: String,
    /// Shared engine secret (`LITMUS_ENGINE_SECRET`); empty = open.
    pub engine_secret: String,
    /// Hosted run (`LITMUS_HOSTED=1`): an engine without a secret answers 503.
    pub hosted: bool,
    /// Minimum characters of a text to detect.
    pub min_chars: usize,
    /// Minimum words of a text to detect.
    pub min_words: usize,
    /// Maximum characters of a text to detect.
    pub max_chars: usize,
    /// Maximum texts per `/v1/detect/batch`.
    pub max_batch: usize,
    /// Maximum upload size for `/v1/extract`, in bytes.
    pub max_upload_bytes: usize,
    /// Content tokens per document window.
    pub window_tokens: usize,
    /// Model context window, in tokens.
    pub max_model_tokens: usize,
    /// `OpenAI`-compatible LLM backend settings.
    pub llm: LlmConfig,
}

/// Settings of the `openai` LLM backend (`LITMUS_LLM_BACKEND=openai`).
#[derive(Debug, Clone)]
pub struct LlmConfig {
    /// Base URL, e.g. `https://inference-api.nousresearch.com/v1`.
    pub base_url: String,
    /// API key (`LITMUS_OPENAI_API_KEY` or `OPENAI_API_KEY`).
    pub api_key: String,
    /// Default model.
    pub model: String,
    /// Editor/judge model for the humanizer review.
    pub editor_model: String,
    /// Extra output tokens for hidden reasoning.
    pub reasoning_headroom: u32,
    /// Request timeout, in seconds.
    pub timeout_seconds: u64,
    /// Automatic retries after a timeout, 429 or 5xx.
    pub max_retries: u32,
}

fn env_str(key: &str, default: &str) -> String {
    env::var(key).map_or_else(|_| default.to_owned(), |v| v.trim().to_owned())
}

fn env_usize(key: &str, default: usize) -> usize {
    env::var(key).ok().and_then(|v| v.trim().parse().ok()).unwrap_or(default)
}

impl Config {
    /// Read the configuration from the environment. `data_dir` defaults to `engine/data` next to the crate.
    #[must_use]
    pub fn from_env() -> Self {
        let engine_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("engine");
        let data_dir = env::var("LITMUS_DATA_DIR_RUST")
            .map_or_else(|_| engine_dir.join("data"), PathBuf::from);
        let hosted = env_str("LITMUS_HOSTED", "") == "1" || env::var("VERCEL").is_ok();
        let openai_key = {
            let k = env_str("LITMUS_OPENAI_API_KEY", "");
            if k.is_empty() { env_str("OPENAI_API_KEY", "") } else { k }
        };
        let model = {
            let m = env_str("LITMUS_OPENAI_MODEL", "");
            if m.is_empty() { "gpt-4.1-mini".to_owned() } else { m }
        };
        let editor = {
            let m = env_str("LITMUS_HUMANIZER_EDITOR", "");
            if m.is_empty() { model.clone() } else { m }
        };
        let base = {
            let b = env_str("LITMUS_OPENAI_BASE_URL", "");
            if b.is_empty() {
                let fallback = env_str("OPENAI_BASE_URL", "");
                if fallback.is_empty() { "https://api.openai.com/v1".to_owned() } else { fallback }
            } else {
                b
            }
        };
        Self {
            host: env_str("LITMUS_HOST", "127.0.0.1"),
            port: u16::try_from(env_usize("LITMUS_PORT", 8787)).unwrap_or(8787),
            data_dir,
            onnx_dir: env::var("LITMUS_ONNX_DIR")
                .map_or_else(|_| engine_dir.join("models").join("onnx"), PathBuf::from),
            model_repo: env_str("LITMUS_MODEL_REPO", "ShantanuT01/vanguard-ai-text-detector"),
            engine_secret: env_str("LITMUS_ENGINE_SECRET", ""),
            hosted,
            min_chars: env_usize("LITMUS_MIN_CHARS", 250),
            min_words: env_usize("LITMUS_MIN_WORDS", 40),
            max_chars: env_usize("LITMUS_MAX_CHARS", 60_000),
            max_batch: env_usize("LITMUS_MAX_BATCH", 20),
            max_upload_bytes: env_usize("LITMUS_MAX_UPLOAD_BYTES", 15 * 1024 * 1024),
            window_tokens: env_usize("LITMUS_WINDOW_TOKENS", 1000),
            max_model_tokens: 1024,
            llm: LlmConfig {
                base_url: base.trim_end_matches('/').to_owned(),
                api_key: openai_key,
                model,
                editor_model: editor,
                reasoning_headroom: u32::try_from(env_usize("LITMUS_OPENAI_REASONING_HEADROOM", 4096))
                    .unwrap_or(4096),
                timeout_seconds: u64::try_from(env_usize("LITMUS_LLM_TIMEOUT_SECONDS", 90)).unwrap_or(90),
                max_retries: u32::try_from(env_usize("LITMUS_LLM_RETRIES", 3)).unwrap_or(3),
            },
        }
    }

    /// Path of an ONNX file in `onnx_dir`.
    #[must_use]
    pub fn onnx_file(&self, name: &str) -> PathBuf {
        self.onnx_dir.join(name)
    }

    /// Path of a data file in `data_dir`.
    #[must_use]
    pub fn data_file(&self, name: &str) -> PathBuf {
        self.data_dir.join(name)
    }
}
