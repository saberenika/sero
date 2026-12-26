//! `OpenAI`-compatible chat client (`LITMUS_LLM_BACKEND=openai`): the same JSON-schema strict mode,
//! `json_object` fallback, reasoning headroom and error mapping as the `openai` backend in `llm_provider.py`,
//! with bounded exponential-backoff retries and a per-request timeout.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::config::LlmConfig;
use crate::error::EngineError;

/// One chat message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    /// `system`, `user` or `assistant`.
    pub role: String,
    /// Message text.
    pub content: String,
}

impl ChatMessage {
    /// A system message.
    #[must_use]
    pub fn system(content: impl Into<String>) -> Self {
        Self { role: "system".into(), content: content.into() }
    }

    /// A user message.
    #[must_use]
    pub fn user(content: impl Into<String>) -> Self {
        Self { role: "user".into(), content: content.into() }
    }
}

/// The answer of one chat call.
#[derive(Debug, Clone)]
pub struct ChatResult {
    /// Text content.
    pub content: String,
    /// Model that answered.
    pub model: String,
    /// Parsed JSON when a schema was requested.
    pub data: Option<Value>,
    /// Finish reason (`stop`, `length`, ...).
    pub finish_reason: Option<String>,
}

/// The client, one per process.
#[derive(Debug, Clone)]
pub struct LlmClient {
    http: reqwest::Client,
    cfg: LlmConfig,
}

/// Turn a JSON schema into the strict form `OpenAI` expects: every object gets `additionalProperties: false`
/// and all of its properties listed in `required` (the same transform as `_strict_schema`).
#[must_use]
pub fn strict_schema(node: &Value) -> Value {
    let Some(obj) = node.as_object() else {
        return node.clone();
    };
    let mut out = Map::new();
    for (k, v) in obj {
        match k.as_str() {
            "properties" => {
                if let Some(props) = v.as_object() {
                    let mut map = Map::new();
                    for (pk, pv) in props {
                        map.insert(pk.clone(), strict_schema(pv));
                    }
                    let mut required: Vec<Value> = map.keys().map(|key| Value::String(key.clone())).collect();
                    required.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
                    out.insert(k.clone(), Value::Object(map));
                    out.insert("required".into(), Value::Array(required));
                    out.insert("additionalProperties".into(), Value::Bool(false));
                }
            }
            "items" => {
                out.insert(k.clone(), strict_schema(v));
            }
            "required" | "additionalProperties" => {}
            _ => {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    Value::Object(out)
}

/// Delay before retry `attempt` (0-based): 250 ms doubling, capped at 8 s.
#[must_use]
pub fn backoff(attempt: u32) -> Duration {
    let shift = attempt.min(5);
    let ms = 250_u64.saturating_mul(1_u64 << shift).min(8000);
    Duration::from_millis(ms)
}

/// Whether an HTTP status is worth retrying (timeout, rate limit, server error).
#[must_use]
pub fn retryable_status(status: u16) -> bool {
    matches!(status, 408 | 429 | 500 | 502 | 503 | 504)
}

fn message_text(body: &Value) -> String {
    body.pointer("/error/message").and_then(Value::as_str).unwrap_or("").to_owned()
}

fn error_for_status(status: u16, body: &Value) -> EngineError {
    let msg = message_text(body);
    let kind = body.pointer("/error/code").and_then(Value::as_str).unwrap_or("");
    if status == 402 || matches!(kind, "insufficient_quota" | "credit_balance_exhausted") {
        return EngineError::new(402, "insufficient_credit", if msg.is_empty() { "The language model account has no credit left." } else { msg.as_str() });
    }
    if matches!(status, 401 | 403) {
        return EngineError::new(502, "llm_error", "The language model API key was refused. Check LITMUS_OPENAI_API_KEY.");
    }
    if matches!(status, 408 | 429) {
        return EngineError::new(503, "llm_unavailable", "The language model service is busy. Try again in a minute.");
    }
    if status >= 500 {
        return EngineError::new(503, "llm_unavailable", "The language model service did not answer. Try again later.");
    }
    EngineError::new(502, "llm_error", format!("The language model service answered with HTTP {status}. {msg}").trim_end().to_owned())
}

impl LlmClient {
    /// Build the client with a 120 s connect timeout.
    #[must_use]
    pub fn new(cfg: LlmConfig) -> Self {
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { http, cfg }
    }

    /// The model name for a caller: an Ollama name maps to the configured model, any other keeps itself.
    #[must_use]
    pub fn model_name<'a>(&'a self, asked: Option<&'a str>) -> &'a str {
        match asked {
            Some(m) if !m.starts_with("qwen2.5") => m,
            _ => self.cfg.model.as_str(),
        }
    }

    /// True when a key is configured.
    #[must_use]
    pub fn has_key(&self) -> bool {
        !self.cfg.api_key.is_empty()
    }

    fn body(&self, messages: &[ChatMessage], model: &str, temperature: f64, max_tokens: u32) -> Value {
        json!({
            "model": model,
            "messages": messages,
            "temperature": temperature,
            "max_completion_tokens": max_tokens.saturating_add(self.cfg.reasoning_headroom),
        })
    }

    /// One chat call with retries, optional strict JSON schema and `json_object` fallback.
    ///
    /// # Errors
    /// Returns an `EngineError` with the Python backend's codes: `llm_error` (502), `llm_unavailable`
    /// (503), `llm_timeout` (504), `llm_bad_json` (502) or `insufficient_credit` (402).
    pub async fn chat(
        &self,
        messages: &[ChatMessage],
        model: Option<&str>,
        json_schema: Option<&Value>,
        temperature: f64,
        max_tokens: u32,
    ) -> Result<ChatResult, EngineError> {
        if !self.has_key() {
            return Err(EngineError::new(503, "llm_error", "The openai backend needs a key: set LITMUS_OPENAI_API_KEY or OPENAI_API_KEY."));
        }
        let model = self.model_name(model);
        let base = self.body(messages, model, temperature, max_tokens);
        let base_map = base.as_object().cloned().unwrap_or_default();
        let mut used_plain = true;
        let mut request = base.clone();
        if let Some(schema) = json_schema {
            used_plain = false;
            let mut map = base_map.clone();
            map.insert(
                "response_format".into(),
                json!({"type": "json_schema", "json_schema": {"name": "result", "schema": strict_schema(schema), "strict": true}}),
            );
            request = Value::Object(map);
        }
        let url = format!("{}/chat/completions", self.cfg.base_url);
        let mut attempt: u32 = 0;
        loop {
            let response = self
                .http
                .post(&url)
                .bearer_auth(&self.cfg.api_key)
                .timeout(Duration::from_secs(self.cfg.timeout_seconds))
                .json(&request)
                .send()
                .await;
            match response {
                Ok(resp) => {
                    let status = resp.status().as_u16();
                    let body: Value = resp.json().await.unwrap_or_else(|_| json!({}));
                    if retryable_status(status) && attempt < self.cfg.max_retries {
                        tokio::time::sleep(backoff(attempt)).await;
                        attempt += 1;
                        continue;
                    }
                    if status == 400 && json_schema.is_some() && !used_plain {
                        // schema not taken: ask for a JSON object with the schema in the system message
                        let mut plain = base_map.clone();
                        plain.insert("response_format".into(), json!({"type": "json_object"}));
                        if let (Some(first), Some(schema)) = (messages.first(), json_schema) {
                            let mut msgs = messages.to_vec();
                            if let Some(m0) = msgs.first_mut() {
                                m0.content = format!("{}\nAnswer with a JSON value that matches this schema: {schema}", first.content);
                            }
                            plain.insert("messages".into(), json!(msgs));
                        }
                        request = Value::Object(plain);
                        used_plain = true;
                        attempt = 0;
                        continue;
                    }
                    if status >= 400 {
                        return Err(error_for_status(status, &body));
                    }
                    let choice = body.pointer("/choices/0").cloned().unwrap_or(Value::Null);
                    let content = choice.pointer("/message/content").and_then(Value::as_str).unwrap_or("").to_owned();
                    let data = if json_schema.is_some() {
                        match serde_json::from_str::<Value>(&content) {
                            Ok(v) => Some(v),
                            Err(_) => {
                                return Err(EngineError::new(502, "llm_bad_json", "The language model did not return valid JSON."));
                            }
                        }
                    } else {
                        None
                    };
                    return Ok(ChatResult {
                        content,
                        model: body.get("model").and_then(Value::as_str).unwrap_or(model).to_owned(),
                        data,
                        finish_reason: choice.get("finish_reason").and_then(Value::as_str).map(str::to_owned),
                    });
                }
                Err(err) => {
                    if err.is_timeout() {
                        if attempt < self.cfg.max_retries {
                            tokio::time::sleep(backoff(attempt)).await;
                            attempt += 1;
                            continue;
                        }
                        return Err(EngineError::new(504, "llm_timeout", format!("The language model did not answer within {} s.", self.cfg.timeout_seconds)));
                    }
                    if attempt < self.cfg.max_retries {
                        tokio::time::sleep(backoff(attempt)).await;
                        attempt += 1;
                        continue;
                    }
                    return Err(EngineError::new(503, "llm_unavailable", "The language model service does not answer. Check the connection."));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_schema_closes_objects_and_requires_every_property() {
        let schema = json!({"type": "object", "properties": {"score": {"type": "integer"}, "why": {"type": "string"}}, "required": ["score"]});
        let strict = strict_schema(&schema);
        assert_eq!(strict["additionalProperties"], json!(false));
        assert_eq!(strict["required"], json!(["score", "why"]));
        assert_eq!(strict["properties"]["score"]["type"], json!("integer"));
    }

    #[test]
    fn strict_schema_recurses_into_arrays_of_objects() {
        let schema = json!({"type": "object", "properties": {"points": {"type": "array", "items": {"type": "object", "properties": {"n": {"type": "integer"}}}}}});
        let strict = strict_schema(&schema);
        assert_eq!(strict["properties"]["points"]["items"]["additionalProperties"], json!(false));
        assert_eq!(strict["properties"]["points"]["items"]["required"], json!(["n"]));
    }

    #[test]
    fn strict_schema_leaves_scalars_alone() {
        assert_eq!(strict_schema(&json!(5)), json!(5));
        assert_eq!(strict_schema(&json!({"enum": ["a"]})), json!({"enum": ["a"]}));
    }

    #[test]
    fn backoff_doubles_and_caps() {
        assert_eq!(backoff(0), Duration::from_millis(250));
        assert_eq!(backoff(1), Duration::from_millis(500));
        assert_eq!(backoff(2), Duration::from_millis(1000));
        assert_eq!(backoff(10), Duration::from_millis(8000));
    }

    #[test]
    fn retryable_statuses_are_timeouts_and_server_errors() {
        for s in [408, 429, 500, 502, 503, 504] {
            assert!(retryable_status(s));
        }
        for s in [400, 401, 402, 404, 422] {
            assert!(!retryable_status(s));
        }
    }

    #[test]
    fn error_mapping_matches_the_python_backend() {
        let e = error_for_status(402, &json!({"error": {"code": "credit_balance_exhausted", "message": "no credits"}}));
        assert_eq!((e.status.as_u16(), e.code), (402, "insufficient_credit"));
        let e = error_for_status(401, &json!({}));
        assert_eq!((e.status.as_u16(), e.code), (502, "llm_error"));
        let e = error_for_status(429, &json!({}));
        assert_eq!((e.status.as_u16(), e.code), (503, "llm_unavailable"));
        let e = error_for_status(500, &json!({}));
        assert_eq!(e.code, "llm_unavailable");
        let e = error_for_status(404, &json!({"error": {"message": "model not found"}}));
        assert_eq!(e.code, "llm_error");
        assert!(e.message.contains("404"));
    }
}
