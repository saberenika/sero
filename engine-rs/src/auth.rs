//! `LITMUS_ENGINE_SECRET` check, the same gate as `_require_secret` in `engine/main.py`.
//!
//! When a secret is set, every request needs `Authorization: Bearer <secret>`. The comparison is
//! constant time (`subtle::ConstantTimeEq`) and never leaks the length of the secret through an error.
//! A hosted engine (`LITMUS_HOSTED=1`) without a secret answers 503 `not_configured`: it never runs open.

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::header::AUTHORIZATION;
use axum::middleware::Next;
use axum::response::Response;
use subtle::ConstantTimeEq;

use crate::error::EngineError;
use crate::state::AppState;

/// Constant-time equality of two byte strings. Different lengths compare unequal without touching the
/// secret bytes.
#[must_use]
pub fn constant_time_eq(given: &[u8], expected: &[u8]) -> bool {
    if given.len() != expected.len() {
        return false;
    }
    given.ct_eq(expected).into()
}

/// The value an `Authorization` header must carry for `secret`: `Bearer <secret>`.
#[must_use]
pub fn expected_header(secret: &str) -> String {
    format!("Bearer {secret}")
}

/// Whether a request with this `Authorization` value may pass, for a configured secret.
#[must_use]
pub fn header_matches(given: Option<&str>, secret: &str) -> bool {
    let Some(given) = given else {
        return false;
    };
    constant_time_eq(given.as_bytes(), expected_header(secret).as_bytes())
}

/// Middleware: enforce the shared secret exactly like the `FastAPI` middleware.
///
/// # Errors
/// `401 unauthorized` when the header is missing or wrong; `503 not_configured` for a hosted engine
/// without a secret.
pub async fn require_secret(
    State(state): State<Arc<AppState>>,
    request: Request,
    next: Next,
) -> Result<Response, EngineError> {
    let secret = state.config.engine_secret.as_str();
    if !secret.is_empty() {
        let given = request
            .headers()
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok());
        if !header_matches(given, secret) {
            return Err(EngineError::unauthorized());
        }
    } else if state.config.hosted {
        return Err(EngineError::not_configured());
    }
    Ok(next.run(request).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_values_match_and_wrong_ones_do_not() {
        assert!(constant_time_eq(b"Bearer s3cret", b"Bearer s3cret"));
        assert!(!constant_time_eq(b"Bearer s3cret", b"Bearer s3crey"));
        assert!(!constant_time_eq(b"Bearer s3cret", b"Bearer s3cre"));
        assert!(!constant_time_eq(b"", b"Bearer s3cret"));
    }

    #[test]
    fn header_needs_the_bearer_prefix_and_exact_secret() {
        assert!(header_matches(Some("Bearer abc"), "abc"));
        assert!(!header_matches(Some("abc"), "abc"));
        assert!(!header_matches(Some("Bearer abc "), "abc"));
        assert!(!header_matches(None, "abc"));
        assert!(!header_matches(Some("Bearer abcd"), "abc"));
    }

    #[test]
    fn expected_header_is_bearer_space_secret() {
        assert_eq!(expected_header("k"), "Bearer k");
    }
}
