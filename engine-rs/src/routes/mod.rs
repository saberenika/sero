//! HTTP routes. Core endpoints first (`/`, `/v1/health`, `/v1/calibration`, `/v1/examples`), then the
//! feature routers, so a router can never shadow a core route (same order as `engine/main.py`).

use std::sync::Arc;

use axum::extract::State;
use axum::http::Uri;
use axum::routing::get;
use axum::{Json, Router, middleware};
use serde_json::{Value, json};

use crate::auth;
use crate::config::VERSION;
use crate::error::EngineError;
use crate::state::AppState;

pub mod detect;

/// Build the application router with the secret middleware on every route.
pub fn app(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(root))
        .route("/v1/health", get(health))
        .route("/v1/calibration", get(calibration_info))
        .route("/v1/examples", get(examples))
        .merge(detect::router())
        .fallback(not_found)
        .method_not_allowed_fallback(method_not_allowed)
        .layer(middleware::from_fn_with_state(Arc::clone(&state), auth::require_secret))
        .with_state(state)
}

/// `GET /`: service banner.
pub async fn root() -> Json<Value> {
    Json(json!({"service": "litmus-engine", "version": VERSION, "docs": "/docs", "health": "/v1/health"}))
}

/// `GET /v1/health`: exact shape of `main.health()`.
pub async fn health(State(state): State<Arc<AppState>>) -> Json<Value> {
    Json(state.health())
}

/// `GET /v1/calibration`: thresholds and benchmark rates behind the verdicts.
pub async fn calibration_info(State(state): State<Arc<AppState>>) -> Json<Value> {
    Json(state.calibration_info.clone())
}

/// `GET /v1/examples`: the six scanner example texts.
pub async fn examples(State(state): State<Arc<AppState>>) -> Json<Value> {
    Json(state.examples.clone())
}

/// Unknown path -> 404 `not_found` in the contract's error shape.
pub async fn not_found(uri: Uri) -> EngineError {
    let _ = uri;
    EngineError::not_found()
}

/// Wrong method -> 405 `method_not_allowed` in the contract's error shape.
pub async fn method_not_allowed() -> EngineError {
    EngineError::method_not_allowed()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    fn state() -> Arc<AppState> {
        AppState::load(Config::from_env()).expect("state")
    }

    #[tokio::test]
    async fn root_banner_has_the_python_shape() {
        let Json(v) = root().await;
        assert_eq!(v["service"], json!("litmus-engine"));
        assert_eq!(v["version"], json!(VERSION));
        assert_eq!(v["docs"], json!("/docs"));
        assert_eq!(v["health"], json!("/v1/health"));
    }

    #[tokio::test]
    async fn health_handler_returns_the_state_health() {
        let s = state();
        let Json(v) = health(State(Arc::clone(&s))).await;
        assert_eq!(v["ok"], json!(true));
        assert_eq!(v["limits"]["min_chars"], json!(250));
        assert_eq!(v["limits"]["min_words"], json!(40));
        assert_eq!(v["limits"]["max_chars"], json!(60000));
        assert_eq!(v["limits"]["max_batch"], json!(20));
    }

    #[tokio::test]
    async fn examples_handler_lists_example_texts() {
        let s = state();
        let Json(v) = examples(State(s)).await;
        let arr = v["examples"].as_array().cloned().unwrap_or_default();
        assert_eq!(arr.len(), 6);
        assert!(arr.first().and_then(|e| e.get("key")).is_some());
    }

    #[tokio::test]
    async fn not_found_and_method_not_allowed_carry_the_error_shape() {
        let nf = not_found(Uri::from_static("/nope")).await.into_response_body();
        assert_eq!(nf, json!({"error": {"code": "not_found", "message": "Not Found"}}));
        let nf = method_not_allowed().await.into_response_body();
        assert_eq!(nf, json!({"error": {"code": "method_not_allowed", "message": "Method Not Allowed"}}));
    }

    trait Body {
        fn into_response_body(self) -> Value;
    }
    impl Body for EngineError {
        fn into_response_body(self) -> Value {
            self.body()
        }
    }
}
